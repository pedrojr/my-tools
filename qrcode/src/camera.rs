//! Captura da câmera em uma thread separada, com leitura automática de QR Code.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use image::{DynamicImage, RgbImage};
use nokhwa::Camera;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};

pub enum CamMsg {
    Frame(RgbImage),
    Found(Vec<String>),
    Error(String),
}

pub struct CameraSession {
    pub rx: Receiver<CamMsg>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl CameraSession {
    pub fn start(repaint: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let handle = std::thread::spawn(move || {
            // nokhwa pode entrar em pânico com drivers problemáticos; vira mensagem de erro
            let tx2 = tx.clone();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&tx, &stop2, &repaint)));
            if r.is_err() {
                let _ = tx2.send(CamMsg::Error(
                    common::tr(
                        "Falha inesperada ao acessar a câmera.",
                        "Unexpected failure while accessing the camera.",
                    )
                    .into(),
                ));
            }
            repaint();
        });
        Self { rx, stop, handle: Some(handle) }
    }
}

impl Drop for CameraSession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run(tx: &Sender<CamMsg>, stop: &AtomicBool, repaint: &dyn Fn()) {
    let format = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestResolution);
    let mut cam = match Camera::new(CameraIndex::Index(0), format) {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(CamMsg::Error(format!(
                "{} ({e})",
                common::tr(
                    "Nenhuma câmera disponível. Verifique se ela está conectada e se o Windows permite o acesso.",
                    "No camera available. Check that it is connected and that Windows allows access to it."
                )
            )));
            return;
        }
    };
    if let Err(e) = cam.open_stream() {
        let _ = tx.send(CamMsg::Error(format!(
            "{} {e}",
            common::tr("Não foi possível abrir a câmera:", "Could not open the camera:")
        )));
        return;
    }

    let mut n: u64 = 0;
    while !stop.load(Ordering::Relaxed) {
        let frame = match cam.frame().and_then(|f| f.decode_image::<RgbFormat>()) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.send(CamMsg::Error(format!(
                    "{} {e}",
                    common::tr("A câmera parou de enviar imagens:", "The camera stopped sending images:")
                )));
                break;
            }
        };
        // converte pelos bytes para não depender da versão da crate `image` usada pelo nokhwa
        let (w, h) = (frame.width(), frame.height());
        let Some(rgb) = RgbImage::from_raw(w, h, frame.into_raw()) else { break };

        n += 1;
        if n.is_multiple_of(3) {
            let texts = crate::decode::decode(&DynamicImage::ImageRgb8(rgb.clone()), false);
            if !texts.is_empty() {
                let _ = tx.send(CamMsg::Found(texts));
                break;
            }
        }
        if tx.send(CamMsg::Frame(rgb)).is_err() {
            break;
        }
        repaint();
    }
    let _ = cam.stop_stream();
}
