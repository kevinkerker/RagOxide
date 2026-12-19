// The grid of an Excel sheet (F-M6): cells of the table elements at their absolute place,
// header rows kept, rows in between left out, columns beyond a window summed up.
import type { CellRange, Document, Element, TableCell } from "$api";

/** Columns the grid shows at once; the rest is named and the box scrolls (F-M6). */
export const GRID_COLUMNS = 8;
/** Rows of one range the grid shows at most; the rest is left out with a line (M51). */
export const GRID_ROWS = 200;

export interface GridCell {
  row: number;
  col: number;
  rowSpan: number;
  colSpan: number;
  text: string;
  header: boolean;
}

/** One row of the grid: a sheet row with its cells, or a line for rows left out. */
export type GridRow =
  { type: "row"; row: number; cells: GridCell[] } | { type: "skip"; from: number; to: number };

export interface Grid {
  sheet: string;
  /** Rows of the sheet: one after the last row of any table on it. */
  total: number;
  /** The marked range, `null` when the sheet is only shown. */
  range: CellRange | null;
  /** First and last row the grid stands for (lageplan line), 0-based. */
  from: number;
  to: number;
  columns: number[];
  rows: GridRow[];
  /** Columns left and right of the window: first and last column, count. */
  more: { from: number; to: number; count: number }[];
}

/** A, B, …, Z, AA, … for the 0-based column. */
export function columnName(col: number): string {
  let name = "";
  for (let n = col + 1; n > 0; n = Math.floor((n - 1) / 26)) {
    name = String.fromCharCode(65 + ((n - 1) % 26)) + name;
  }
  return name;
}

interface SheetTable {
  range: CellRange;
  cells: TableCell[];
}

/** Table elements on `sheet` with their absolute range. */
function tablesOn(content: Document, sheet: string): SheetTable[] {
  const tables: SheetTable[] = [];
  for (const element of content.elements as Element[]) {
    if (element.kind.type !== "table") continue;
    const anchor = element.anchors.find((a) => a.type === "sheet" && a.sheet === sheet);
    if (anchor?.type !== "sheet") continue;
    tables.push({ range: anchor.range, cells: element.kind.cells });
  }
  return tables;
}

/** A cell at its absolute place: from its own anchor, else from the table's origin. */
function placed(table: SheetTable, cell: TableCell): GridCell {
  const own = cell.anchor?.type === "sheet" ? cell.anchor.range : null;
  return {
    row: own ? own.start_row : table.range.start_row + cell.row,
    col: own ? own.start_col : table.range.start_col + cell.col,
    rowSpan: Math.max(1, cell.row_span),
    colSpan: Math.max(1, cell.col_span),
    text: cell.text,
    header: cell.column_header,
  };
}

const meets = (a: CellRange, b: CellRange) =>
  a.start_row <= b.end_row &&
  b.start_row <= a.end_row &&
  a.start_col <= b.end_col &&
  b.start_col <= a.end_col;

/** Whether the sheet has any table cell. */
export function hasCells(content: Document, sheet: string): boolean {
  return tablesOn(content, sheet).some((table) => table.cells.length > 0);
}

/**
 * The grid for `range` on `sheet` (a target's anchor), or for the first table of the sheet
 * when `range` is `null` (sheet only shown).
 */
export function gridOf(content: Document, sheet: string, range: CellRange | null): Grid {
  const all = tablesOn(content, sheet);
  const total = all.reduce((max, table) => Math.max(max, table.range.end_row + 1), 0);
  const tables = range ? all.filter((table) => meets(table.range, range)) : all.slice(0, 1);
  const area = range ?? tables[0]?.range ?? { start_row: 0, start_col: 0, end_row: 0, end_col: 0 };
  const cells = tables.flatMap((table) => table.cells.map((cell) => placed(table, cell)));
  const table: CellRange = tables.length
    ? {
        start_row: Math.min(...tables.map((t) => t.range.start_row)),
        start_col: Math.min(...tables.map((t) => t.range.start_col), area.start_col),
        end_row: Math.max(...tables.map((t) => t.range.end_row)),
        end_col: Math.max(...tables.map((t) => t.range.end_col), area.end_col),
      }
    : area;

  // Rows: header rows of the tables, then the range, at most GRID_ROWS of it.
  const wanted = new Set<number>();
  for (const cell of cells) {
    if (cell.header) for (let r = cell.row; r < cell.row + cell.rowSpan; r++) wanted.add(r);
  }
  const lastShown = Math.min(area.end_row, area.start_row + GRID_ROWS - 1);
  for (let r = area.start_row; r <= lastShown; r++) wanted.add(r);
  const shownRows = [...wanted].sort((a, b) => a - b);

  // Columns: a window of GRID_COLUMNS from the table's first column, or from the range's.
  const start = area.end_col - table.start_col < GRID_COLUMNS ? table.start_col : area.start_col;
  const end = Math.min(table.end_col, Math.max(area.end_col, start + GRID_COLUMNS - 1));
  const columns = Array.from({ length: end - start + 1 }, (_, i) => start + i);
  const more: Grid["more"] = [];
  if (start > table.start_col)
    more.push({ from: table.start_col, to: start - 1, count: start - table.start_col });
  if (end < table.end_col)
    more.push({ from: end + 1, to: table.end_col, count: table.end_col - end });

  const rows: GridRow[] = [];
  const segments: number[][] = [];
  shownRows.forEach((row, i) => {
    if (i > 0 && row > shownRows[i - 1] + 1) {
      rows.push({ type: "skip", from: shownRows[i - 1] + 1, to: row - 1 });
      segments.push([]);
    }
    if (segments.length === 0) segments.push([]);
    segments.at(-1)!.push(row);
    rows.push({ type: "row", row, cells: [] });
  });
  if (area.end_row > lastShown) rows.push({ type: "skip", from: lastShown + 1, to: area.end_row });

  // Each cell appears in the first shown row of its span within each run of shown rows,
  // spanning only rows and columns of that run and of the window.
  const byRow = new Map(rows.flatMap((r) => (r.type === "row" ? [[r.row, r] as const] : [])));
  for (const cell of cells) {
    const left = Math.max(cell.col, start);
    const right = Math.min(cell.col + cell.colSpan - 1, end);
    if (left > right) continue;
    for (const segment of segments) {
      const inside = segment.filter((r) => r >= cell.row && r < cell.row + cell.rowSpan);
      if (inside.length === 0) continue;
      byRow.get(inside[0])!.cells.push({
        ...cell,
        row: inside[0],
        col: left,
        rowSpan: inside.length,
        colSpan: right - left + 1,
      });
    }
  }
  for (const row of byRow.values()) row.cells.sort((a, b) => a.col - b.col);

  return {
    sheet,
    total,
    range,
    from: area.start_row,
    to: area.end_row,
    columns,
    rows,
    more,
  };
}

/** What stands in a table row: cells with their spans and empty places, in column order. */
export type GridSlot =
  { type: "cell"; cell: GridCell } | { type: "empty"; row: number; col: number };

/** The slots of each shown row; places covered by a span of an earlier cell are left out. */
export function slotsOf(grid: Grid): Map<number, GridSlot[]> {
  const covered = new Set<string>();
  const slots = new Map<number, GridSlot[]>();
  for (const row of grid.rows) {
    if (row.type !== "row") continue;
    const line: GridSlot[] = [];
    const starts = new Map(row.cells.map((cell) => [cell.col, cell]));
    for (const col of grid.columns) {
      if (covered.has(`${row.row}:${col}`)) continue;
      const cell = starts.get(col);
      if (!cell) {
        line.push({ type: "empty", row: row.row, col });
        continue;
      }
      line.push({ type: "cell", cell });
      // Covered places below in the same run of rows and to the right.
      const runRows = grid.rows.filter(
        (r) => r.type === "row" && r.row >= row.row && r.row < row.row + cell.rowSpan,
      );
      for (const r of runRows) {
        if (r.type !== "row") continue;
        for (let c = cell.col; c < cell.col + cell.colSpan; c++) covered.add(`${r.row}:${c}`);
      }
    }
    slots.set(row.row, line);
  }
  return slots;
}

/** Whether the grid cell lies in the marked range. */
export function inRange(cell: { row: number; col: number }, range: CellRange | null): boolean {
  return (
    range !== null &&
    cell.row >= range.start_row &&
    cell.row <= range.end_row &&
    cell.col >= range.start_col &&
    cell.col <= range.end_col
  );
}
