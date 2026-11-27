// Command genicon draws the gmeet icon and writes it as a PNG.
//
//	go run ./tools/genicon cmd/gmeet/Icon.png
package main

import (
	"image"
	"image/color"
	"image/png"
	"log"
	"os"
)

const (
	size  = 256
	scale = 4 // supersampling factor, for smooth edges
)

var (
	green = color.NRGBA{R: 0x0b, G: 0x80, B: 0x43, A: 0xff}
	white = color.NRGBA{R: 0xff, G: 0xff, B: 0xff, A: 0xff}
)

// roundRect reports whether (x, y) is inside a rectangle with rounded corners.
func roundRect(x, y, x0, y0, x1, y1, r float64) bool {
	if x < x0 || x > x1 || y < y0 || y > y1 {
		return false
	}
	cx := min(max(x, x0+r), x1-r)
	cy := min(max(y, y0+r), y1-r)
	dx, dy := x-cx, y-cy
	return dx*dx+dy*dy <= r*r
}

// lens reports whether (x, y) is inside the trapezoid on the camera's right.
func lens(x, y float64) bool {
	const x0, x1 = 164.0, 208.0
	if x < x0 || x > x1 {
		return false
	}
	t := (x - x0) / (x1 - x0)
	half := 14 + t*26
	return y >= 128-half && y <= 128+half
}

func pixel(x, y float64) color.NRGBA {
	switch {
	case roundRect(x, y, 48, 84, 158, 172, 14), lens(x, y):
		return white
	case roundRect(x, y, 8, 8, 248, 248, 52):
		return green
	default:
		return color.NRGBA{}
	}
}

func main() {
	if len(os.Args) != 2 {
		log.Fatal("usage: genicon <output.png>")
	}

	img := image.NewNRGBA(image.Rect(0, 0, size, size))
	for py := range size {
		for px := range size {
			var r, g, b, a float64
			for sy := range scale {
				for sx := range scale {
					c := pixel(
						float64(px)+(float64(sx)+0.5)/scale,
						float64(py)+(float64(sy)+0.5)/scale,
					)
					alpha := float64(c.A) / 255
					r += float64(c.R) * alpha
					g += float64(c.G) * alpha
					b += float64(c.B) * alpha
					a += alpha
				}
			}
			if a == 0 {
				continue
			}
			img.SetNRGBA(px, py, color.NRGBA{
				R: uint8(r / a),
				G: uint8(g / a),
				B: uint8(b / a),
				A: uint8(a / (scale * scale) * 255),
			})
		}
	}

	f, err := os.Create(os.Args[1])
	if err != nil {
		log.Fatal(err)
	}
	if err := png.Encode(f, img); err != nil {
		log.Fatal(err)
	}
	if err := f.Close(); err != nil {
		log.Fatal(err)
	}
}
