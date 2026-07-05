#import "@preview/cetz:0.5.2"

#let frame = int(sys.inputs.at("frame", default: "0"))
#let t = frame / 60
#let width = 1280pt
#let height = 720pt

#set page(width: width, height: height, margin: 0pt, fill: rgb("10131a"))

#cetz.canvas(length: 1pt, {
  import cetz.draw: *

  rect((0, 0), (1280, 720), fill: rgb("10131a"), stroke: none)

  // A moving horizon/grid backdrop.
  for i in range(26) {
    let x = i * 52
    line((x, 0), (640 + (x - 640) * 0.24, 400), stroke: rgb("243447") + 0.6pt)
  }
  for i in range(12) {
    let y = 420 + i * 28
    line((0, y), (1280, y), stroke: rgb("243447") + 0.45pt)
  }

  // Animated orbiting markers.
  for i in range(96) {
    let phase = i / 96 * 360deg + t * 42deg
    let wobble = calc.sin(phase * 2 + t * 70deg)
    let r = 80 + calc.rem(i * 37, 240)
    let x = 640 + calc.cos(phase) * r
    let y = 330 + calc.sin(phase) * r * 0.42 + wobble * 34
    let alpha = 35% + calc.rem(i * 13, 55) * 1%
    circle((x, y), radius: 3 + calc.rem(i, 5), fill: rgb(102, 217, 239, alpha), stroke: none)
  }

  // Rotating rectangular "camera target".
  for i in range(28) {
    let phase = i / 28 * 360deg + t * 95deg
    let x = 640 + calc.cos(phase) * 210
    let y = 330 + calc.sin(phase) * 95
    rect(
      (x - 12, y - 8),
      (x + 12, y + 8),
      fill: rgb(249, 215, 126, 72%),
      stroke: rgb("fff6cc") + 0.5pt,
    )
  }

  // Foreground bars, also animated so every frame changes.
  for i in range(22) {
    let x = i * 64
    let h = 80 + calc.sin(t * 110deg + i * 19deg) * 48
    rect((x, 720), (x + 34, 720 - h), fill: rgb(255, 107, 107, 55%), stroke: none)
  }
})
