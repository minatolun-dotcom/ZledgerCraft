import { api, chooseExportFolder } from "./api";

export type PdfTable = { header: string[]; rows: string[][] };

function cleanText(s: string | null | undefined): string {
  return (s ?? "").replace(/\s+/g, " ").trim();
}

function rowCells(tr: Element): string[] {
  return Array.from(tr.querySelectorAll("td, th")).map((c) => cleanText(c.textContent));
}

// Read the visible print area on the screen: short text lines and tables.
export function collectPdfData(root: Element): { lines: string[]; tables: PdfTable[] } {
  const lines: string[] = [];
  const tables: PdfTable[] = [];
  const isInvoice = root.classList.contains("invoice-print");

  if (isInvoice) {
    root
      .querySelectorAll(
        ".inv-company, .inv-lines, .inv-title, .inv-against, .inv-label, .inv-strong, .inv-words"
      )
      .forEach((el) => {
        const t = cleanText(el.textContent);
        if (t && !lines.includes(t)) lines.push(t);
      });
  } else {
    root.querySelectorAll("h2, h3, p, .report-note, .state-msg").forEach((el) => {
      if (el.closest(".no-print") || el.closest("table") || el.closest(".menu")) return;
      const t = cleanText(el.textContent);
      if (t && t.length <= 200 && !lines.includes(t)) lines.push(t);
    });
  }

  root.querySelectorAll("table").forEach((table) => {
    if (table.closest(".no-print")) return;
    const headerRow = table.querySelector("thead tr");
    const header = headerRow ? rowCells(headerRow) : [];
    const bodyRows = Array.from(table.querySelectorAll("tbody tr"))
      .map(rowCells)
      .filter((r) => r.length > 0 && r.some((c) => c !== ""));
    const footRows = Array.from(table.querySelectorAll("tfoot tr")).map(rowCells);
    if (header.length > 0) {
      const rows = [...bodyRows, ...footRows];
      if (rows.length > 0) tables.push({ header, rows });
    } else {
      const rows = Array.from(table.querySelectorAll("tr"))
        .map(rowCells)
        .filter((r) => r.length > 0 && r.some((c) => c !== ""));
      if (rows.length > 0) tables.push({ header: [], rows });
    }
  });

  return { lines: lines.slice(0, 14), tables };
}

// Save the given screen area as a PDF in the chosen folder.
export async function savePdfFrom(
  root: Element,
  fileStem: string,
  title: string
): Promise<string | null> {
  const { lines, tables } = collectPdfData(root);
  if (lines.length === 0 && tables.length === 0) {
    throw new Error("Nothing to save as PDF on this screen.");
  }
  const folder = await chooseExportFolder();
  if (folder === null) return null;
  return api.savePdf(fileStem, title, lines, tables, folder ?? null);
}

// Save the current report screen as a PDF.
export async function saveScreenPdf(fileStem?: string): Promise<string | null> {
  const title = cleanText(document.querySelector(".titlebar h1")?.textContent ?? "") || "Report";
  const root = document.querySelector(".screen main.content");
  if (!root) throw new Error("Nothing to save as PDF on this screen.");
  const stem =
    fileStem ||
    title
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
  return savePdfFrom(root, stem || "report", title);
}
