// Copyright (c) 2026 Torviello.
// T-DSN-1: a real table that names each value when its rows stack.
import { expect, test } from "bun:test";
import { createRawSnippet } from "svelte";
import { render } from "svelte/server";

import DataTable from "@torviello/design/src/ui/molecules/DataTable.svelte";

const columns = [
  { key: "name", label: "Model" },
  { key: "size", label: "Size, MB", numeric: true },
];
const rows = [{ name: "resnet", size: 98 }, { name: "whisper", size: null }];
const base = { caption: "Models", columns, rows, rowKey: "name", empty: "No models yet" };

test("renders a captioned table with column and row headers", () => {
  const html = render(DataTable, { props: base }).html;
  expect(html).toMatch(/<table[^>]*>.*<caption[^>]*>Models<\/caption>/s);
  expect(html.match(/<th [^>]*scope="col"/g)).toHaveLength(2);
  expect(html.match(/<th [^>]*scope="row"/g)).toHaveLength(2);
  expect(html).toContain(">98<");
  expect(html).not.toContain("null");
  expect(html).not.toContain("No models yet");
});

test("every cell carries its column name for the stacked layout, hidden from screen readers", () => {
  const html = render(DataTable, { props: base }).html;
  expect(html.match(/class="tv-table__name" aria-hidden="true">Model</g)).toHaveLength(2);
  expect(html.match(/class="tv-table__name" aria-hidden="true">Size, MB</g)).toHaveLength(2);
  // the roles keep the table a table when CSS turns its rows into blocks
  expect(html).toContain('role="table"');
  expect(html.match(/role="cell"/g)).toHaveLength(2);
  expect(html.match(/data-numeric="true"/g)).toHaveLength(3);
});

test("no rows shows the empty text across the whole table", () => {
  const html = render(DataTable, { props: { ...base, rows: [] } }).html;
  expect(html).toMatch(/colspan="2"[^>]*>No models yet</);
  expect(html).toContain("Models");
});

test("the cell snippet replaces the plain value", () => {
  const cell = createRawSnippet<[Record<string, unknown>, { key: string }]>((row, column) => ({
    render: () => `<b>${String(column().key)}:${String(row().name)}</b>`,
  }));
  const html = render(DataTable, { props: { ...base, cell } }).html;
  expect(html).toContain("<b>size:whisper</b>");
});
