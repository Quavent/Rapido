export type Language = 'en' | 'tr';
/** A .qrpt report. Give it data, get a PDF. */
export class Report {
  /** @param report The JSON text or the parsed object of a .qrpt file. */
  constructor(report: string | object);
  /** Opens a .qrpt file (Node.js only). */
  static load(path: string | URL): Promise<Report>;
  /** Sets the rows of a data source. Dates, Uint8Array images and bigint values are converted for you. */
  setData(name: string, rows: Iterable<object>): this;
  /** Creates the PDF. */
  toPdf(): Promise<Uint8Array>;
  /** Creates the PDF and writes it to a file (Node.js only). */
  savePdf(path: string | URL): Promise<void>;
  /** Notes from the last PDF, such as text that did not fit or a missing font. */
  warnings: string[];
  /** Language of error messages and warnings. Default: 'en'. */
  language: Language;
}
/** Makes a TrueType font available to all reports. */
export function addFont(ttf: Uint8Array | ArrayBuffer, options?: { language?: Language }): Promise<void>;
/** Converts a FastReport .NET .frx file. Issues marked `manual` were not converted. */
export function convertFrx(frx: Uint8Array | ArrayBuffer | string, name?: string, options?: { language?: Language }): Promise<{ report: object; issues: { manual: boolean; text: string }[] }>;
