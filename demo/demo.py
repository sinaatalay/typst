from pathlib import Path

import typst
from library import save_png


def main() -> None:
    document = typst.page(
        typst.grid(
            typst.box("Technical Lecture Board", fill="#f9d77e"),
            typst.grid(
                typst.box("Figure Region", fill="#a7d8ff"),
                typst.grid(
                    typst.box("Equation / Step 1", fill="#d7f5c8"),
                    typst.box("Equation / Step 2", fill="#d7f5c8"),
                    columns=[typst.fraction(1)],
                    rows=[typst.fraction(1), typst.fraction(1)],
                    row_gutter=30,
                ),
                columns=[typst.fraction(1.4), typst.fraction(1)],
                rows=[typst.fraction(1)],
                column_gutter=28,
            ),
            typst.box("Answer / Emphasis Box", fill="#ffb3a7"),
            columns=[typst.fraction(1)],
            rows=[88, typst.fraction(1), 96],
            row_gutter=28,
        ),
        width=1280,
        height=720,
        margin=24,
    )

    out = Path(__file__).with_name("out") / "basic-layout.png"
    save_png(document, out)
    print(f"Wrote {out}")


if __name__ == "__main__":
    main()
