from __future__ import annotations

class fraction:
    weight: float

    def __init__(self, weight: float = 1.0) -> None: ...


class content: ...


def box(
    body: str,
    *,
    fill: str = "#d8ebff",
    width: int | float | fraction | None = None,
    height: int | float | fraction | None = None,
) -> content: ...


def grid(
    *children: content,
    columns: list[int | float | fraction | None],
    rows: list[int | float | fraction | None],
    column_gutter: float = 0,
    row_gutter: float = 0,
    width: int | float | fraction | None = None,
    height: int | float | fraction | None = None,
) -> content: ...


def page(body: content, *, width: float, height: float, margin: float = 0) -> content: ...
