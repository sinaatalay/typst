#import "@preview/cetz:0.5.2": canvas, draw

#let sin-fn(x) = calc.sin(x)
#let approx-fns = (
  x => x - calc.pow(x, 3) / 6,
  x => x - calc.pow(x, 3) / 6 + calc.pow(x, 5) / 120,
  x => x - calc.pow(x, 3) / 6 + calc.pow(x, 5) / 120 - calc.pow(x, 7) / 5040,
)

// Direct primitive renderer:
// - no cetz-plot
// - no axis labels or legend
// - each frame only produces primitive polygons/lines for the current x-window
#let render(frame, total: 120, samples: 50) = {
  let width = 12.0
  let height = 8.0
  let ymin = -2.5
  let ymax = 2.5

  // This is the animated value. The visible x-window slides over time.
  let t = frame / (total - 1)
  let center = -0.2 * calc.pi + calc.sin(t * 360deg) * 0.55 * calc.pi
  let half = 1.3 * calc.pi
  let xmin = center - half
  let xmax = center + half

  let to-view(x, y) = (
    (x - xmin) / (xmax - xmin) * width,
    (y - ymin) / (ymax - ymin) * height,
  )

  let sample(f) = range(samples).map(i => {
    let x = xmin + i / (samples - 1) * (xmax - xmin)
    to-view(x, f(x))
  })

  canvas({
    import draw: *

    // Primitive viewport frame and x-axis.
    line((0, 0), (width, 0), (width, height), (0, height),
      close: true,
      stroke: rgb(170, 170, 170),
      fill: none,
    )
    line(to-view(xmin, 0), to-view(xmax, 0),
      stroke: rgb(190, 190, 190),
      fill: none,
    )

    // If x = 0 is visible, draw the y-axis.
    if xmin <= 0 and xmax >= 0 {
      line(to-view(0, ymin), to-view(0, ymax),
        stroke: rgb(190, 190, 190),
        fill: none,
      )
    }

    // Filled approximation error regions.
    for f in approx-fns {
      let poly = sample(f) + sample(sin-fn).rev()
      line(..poly,
        close: true,
        stroke: none,
        fill: rgb(0, 80, 210, 55),
      )
    }

    // True sin curve.
    line(..sample(sin-fn),
      stroke: black,
      fill: none,
    )
  })
}
