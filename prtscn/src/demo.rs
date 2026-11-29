//! Renderização de demonstração para conferir o visual sem abrir o overlay.
//! Uso (só em build de debug): `prtscn --demo saida.png [pt-BR|en]`.

use tiny_skia::Pixmap;

use common::tr;

use crate::annotations::Anotacao;
use crate::objects;
use crate::render::{self, Cor};
use crate::text::Fontes;
use crate::toolbar::{Barra, EstadoBarra, Ferramenta, Popup};

pub fn gerar(caminho: &str, fontes: &Fontes) {
    let (w, h) = (1600u32, 900u32);
    let s = 1.0;
    let mut px = Pixmap::new(w, h).unwrap();
    // Fundo imitando uma janela qualquer.
    render::rr_preenchido(&mut px, 0.0, 0.0, w as f32, h as f32, 0.0, Cor::hex(0xF8FAFC));
    render::rr_preenchido(&mut px, 0.0, 0.0, w as f32, 46.0, 0.0, Cor::hex(0x1E293B));
    for i in 0..12 {
        render::rr_preenchido(&mut px, 60.0, 90.0 + i as f32 * 60.0, 420.0, 34.0, 6.0, Cor::hex(0xE2E8F0));
    }

    // Escurece fora da seleção.
    let sel = (520.0f32, 300.0f32, 1020.0f32, 560.0f32);
    let mut escuro = px.clone();
    for p in escuro.data_mut().as_chunks_mut::<4>().0 {
        p[0] = ((p[0] as u32 * 105 + 38 * 150) / 255) as u8;
        p[1] = ((p[1] as u32 * 105 + 32 * 150) / 255) as u8;
        p[2] = ((p[2] as u32 * 105 + 30 * 150) / 255) as u8;
    }

    let anot = vec![
        Anotacao::Objeto {
            tipo: objects::Tipo::Usuario,
            centro: (600.0, 420.0),
            lado: 64.0,
            rotulo: tr("Cliente", "Client").into(),
            tamanho: 13.0,
        },
        Anotacao::Objeto {
            tipo: objects::Tipo::LoadBalancer,
            centro: (760.0, 420.0),
            lado: 64.0,
            rotulo: "Load balancer".into(),
            tamanho: 13.0,
        },
        Anotacao::Objeto {
            tipo: objects::Tipo::Servidor,
            centro: (920.0, 360.0),
            lado: 64.0,
            rotulo: "API".into(),
            tamanho: 13.0,
        },
        Anotacao::Objeto {
            tipo: objects::Tipo::BancoDeDados,
            centro: (1080.0, 360.0),
            lado: 64.0,
            rotulo: "Postgres".into(),
            tamanho: 13.0,
        },
        Anotacao::Objeto {
            tipo: objects::Tipo::Cache,
            centro: (920.0, 520.0),
            lado: 64.0,
            rotulo: "Redis".into(),
            tamanho: 13.0,
        },
        Anotacao::Objeto {
            tipo: objects::Tipo::Fila,
            centro: (1080.0, 520.0),
            lado: 64.0,
            rotulo: tr("Fila", "Queue").into(),
            tamanho: 13.0,
        },
        Anotacao::Seta { a: (636.0, 420.0), b: (722.0, 420.0), cor: Cor::hex(0x334155), espessura: 2.5 },
        Anotacao::Seta { a: (796.0, 410.0), b: (884.0, 370.0), cor: Cor::hex(0x334155), espessura: 2.5 },
        Anotacao::Seta { a: (956.0, 360.0), b: (1044.0, 360.0), cor: Cor::hex(0x334155), espessura: 2.5 },
        Anotacao::Linha { a: (920.0, 426.0), b: (920.0, 482.0), cor: Cor::hex(0x334155), espessura: 2.5 },
        Anotacao::Seta { a: (950.0, 394.0), b: (1048.0, 486.0), cor: Cor::hex(0x334155), espessura: 2.5 },
        Anotacao::Retangulo {
            a: (860.0, 300.0),
            b: (1150.0, 600.0),
            cor: Cor::hex(0xEF4444),
            espessura: 3.0,
            arredondado: true,
        },
        Anotacao::Texto { pos: (870.0, 610.0), texto: "Backend".into(), cor: Cor::hex(0xEF4444), tamanho: 20.0 },
        Anotacao::Lapis {
            pontos: (0..40).map(|i| (560.0 + i as f32 * 5.0, 520.0 + (i as f32 * 0.4).sin() * 14.0)).collect(),
            cor: Cor::hex(0x22C55E),
            espessura: 3.0,
        },
    ];
    let mut camada = px.clone();
    for a in &anot {
        a.desenhar(&mut camada, fontes, None, None);
    }

    let mut quadro = escuro;
    let sel_full = (500.0f32, 280.0f32, 1180.0f32, 660.0f32);
    let _ = sel;
    let (x0, y0, x1, y1) = (sel_full.0 as usize, sel_full.1 as usize, sel_full.2 as usize, sel_full.3 as usize);
    {
        let src = camada.data();
        let dst = quadro.data_mut();
        for y in y0..y1 {
            let o = (y * w as usize + x0) * 4;
            dst[o..o + (x1 - x0) * 4].copy_from_slice(&src[o..o + (x1 - x0) * 4]);
        }
    }
    if let Some(p) =
        render::retangulo_arredondado(sel_full.0, sel_full.1, sel_full.2 - sel_full.0, sel_full.3 - sel_full.1, 0.0)
    {
        render::contornar(&mut quadro, &p, Cor::hex(0x6366F1), 1.5, None);
    }

    let barra = Barra::nova(w as f32, s);
    let estado = EstadoBarra {
        ferramenta: Some(Ferramenta::Objeto(objects::Tipo::BancoDeDados)),
        cor: Cor::hex(0xF97316),
        tamanho_texto: 20.0,
        espessura: 2.0,
        fundo_cinza: false,
        pode_desfazer: true,
        pode_refazer: false,
        fixa: false,
        popup: Some(Popup::Objetos),
        hover: None,
        hover_popup: Some(3),
        abertura: 1.0,
    };
    barra.desenhar(&mut quadro, fontes, &estado);

    let rgba = crate::capture::bgra_para_rgba(&quadro);
    let arq = std::fs::File::create(caminho).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(arq), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgba).unwrap();

    // Segunda imagem: popup de cores e dica.
    let mut q2 = Pixmap::new(w, 260).unwrap();
    render::rr_preenchido(&mut q2, 0.0, 0.0, w as f32, 260.0, 0.0, Cor::hex(0x334155));
    let estado2 =
        EstadoBarra { popup: Some(Popup::Cores), ferramenta: Some(Ferramenta::Seta), hover_popup: Some(5), ..estado };
    barra.desenhar(&mut q2, fontes, &estado2);
    let rgba = crate::capture::bgra_para_rgba(&q2);
    let arq = std::fs::File::create(caminho.replace(".png", "_cores.png")).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(arq), w, 260);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgba).unwrap();
}
