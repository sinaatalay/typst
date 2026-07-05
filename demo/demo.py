from pathlib import Path

import typst
from library import save_png


def main() -> None:
    document = typst.page(
        typst.grid(
            columns=[typst.fr(1)],
            rows=[88, typst.fr(1), 96],
            row_gutter=28,
            children=[
                typst.box("Technical Lecture Board", key="title", fill="#f9d77e"),
                typst.grid(
                    columns=[typst.fr(1.4), typst.fr(1)],
                    rows=[typst.fr(1)],
                    column_gutter=28,
                    children=[
                        typst.box("Figure Region", key="figure", fill="#a7d8ff"),
                        typst.grid(
                            columns=[typst.fr(1)],
                            rows=[typst.fr(1), typst.fr(1)],
                            row_gutter=20,
                            children=[
                                typst.box("Equation / Step 1", key="step-1", fill="#d7f5c8"),
                                typst.box("Equation / Step 2", key="step-2", fill="#d7f5c8"),
                            ],
                        ),
                    ],
                ),
                typst.box("Answer / Emphasis Box", key="answer", fill="#ffb3a7"),
            ],
        ),
        width=1280,
        height=720,
        margin=64,
    )

    out = Path(__file__).with_name("out") / "basic-layout.png"
    save_png(document, out)
    print(f"Wrote {out}")


if __name__ == "__main__":
    main()
