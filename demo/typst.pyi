from __future__ import annotations

from typing import TypeAlias


class Fr:
    weight: float

    def __init__(self, weight: float = 1.0) -> None: ...


Size: TypeAlias = int | float | Fr | None


class Page: ...


class Box:
    body: str
    key: str
    fill: str


class Grid: ...


Node: TypeAlias = Box | Grid


class LayoutBox:
    key: str
    body: str
    fill: str
    x: float
    y: float
    width: float
    height: float


class LayoutFrame:
    width: float
    height: float
    boxes: list[LayoutBox]


def fr(weight: float = 1.0) -> Fr: ...


def box(
    body: str,
    *,
    key: str | None = None,
    fill: str = "#d8ebff",
    width: Size = None,
    height: Size = None,
) -> Box: ...


def grid(
    columns: list[Size],
    rows: list[Size],
    children: list[Node],
    *,
    column_gutter: float = 0,
    row_gutter: float = 0,
    width: Size = None,
    height: Size = None,
) -> Grid: ...


def page(body: Node, *, width: float, height: float, margin: float = 0) -> Page: ...


def layout(document: Page) -> LayoutFrame: ...
