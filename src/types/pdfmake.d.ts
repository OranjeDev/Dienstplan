// Schmale Typen für den genutzten Teil von pdfmake. Bewusst ohne
// @types/pdfmake, das die globalen Node-Typen in das Browserprojekt zöge.

declare module "pdfmake/build/pdfmake.js" {
  type Style = {
    fontSize?: number
    bold?: boolean
    color?: string
    alignment?: "left" | "center" | "right"
    margin?: number[]
    noWrap?: boolean
    width?: number | string
  }

  export type TableCell = string | (Style & { text: string; fillColor?: string; rowSpan?: number })

  export type Content = Style & {
    text?: string
    columns?: Content[]
    columnGap?: number
    stack?: Content[]
    unbreakable?: boolean
    layout?: Record<string, () => number | string>
    table?: { headerRows?: number; dontBreakRows?: boolean; widths: (number | string)[]; body: TableCell[][] }
  }

  export type TDocumentDefinitions = {
    info?: { title?: string; creator?: string }
    pageSize?: string
    pageOrientation?: "portrait" | "landscape"
    pageMargins?: number[]
    footer?: (page: number, pages: number) => Content
    content: Content[]
  }

  const pdfMake: {
    addVirtualFileSystem(vfs: Record<string, string>): void
    setUrlAccessPolicy(policy: (url: string) => boolean): void
    createPdf(definition: TDocumentDefinitions): { getBuffer(): Promise<Uint8Array> }
  }
  export default pdfMake
}

declare module "pdfmake/build/vfs_fonts.js" {
  const vfs: Record<string, string>
  export default vfs
}
