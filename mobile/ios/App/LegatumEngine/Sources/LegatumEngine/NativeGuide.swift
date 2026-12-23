import SwiftUI

// How to Play (plans/native-client.md, Phase 2b): the Guide's own chapters, as the web's phone reads them. The text is
// app/src/ui/GuideContent.tsx written out by app/src/ui/guideExport.test.tsx to app/public/guide/phone.json, which the
// web build carries and the app bundles (Capacitor copies app/dist to public/); nothing is rewritten here. A contents
// page, then a page per chapter with Next chapter (or Done) in the bottom-right slot.

/// The Guide's chapters (`guide/phone.json`).
struct GuideBook: Decodable {
    let chapters: [GuideChapter]

    /// The chapters bundled with the app, or nil if the file is missing or unreadable.
    static func bundled() -> GuideBook? {
        guard let web = Bundle.main.url(forResource: "public", withExtension: nil),
              let data = try? Data(contentsOf: web.appendingPathComponent("guide/phone.json")) else { return nil }
        return try? JSONDecoder().decode(GuideBook.self, from: data)
    }
}

struct GuideChapter: Decodable, Identifiable {
    let id: String
    let label: String
    let blocks: [GuideBlock]
}

/// One block: `h` heading, `h4` subheading, `p` paragraph, `li` list item, `dt` term, `dd` its definition, `q` a
/// quotation, `row` a table row. The text marks bold as `**…**` (inline Markdown).
struct GuideBlock: Decodable {
    let k: String
    let t: String
}

/// The block's text at `size`, its bold in the bold face; plain if the Markdown does not read.
private func guideText(_ markdown: String, _ size: CGFloat) -> Text {
    let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
    guard var styled = try? AttributedString(markdown: markdown, options: options) else {
        return Text(markdown).font(Atlas.body(size))
    }
    let bold = styled.runs.filter { $0.inlinePresentationIntent?.contains(.stronglyEmphasized) == true }.map(\.range)
    for range in bold {
        styled[range].inlinePresentationIntent = nil
        styled[range].font = Atlas.strong(size)
    }
    return Text(styled).font(Atlas.body(size))
}

/// A heading's words with no Markdown marks.
private func guidePlain(_ markdown: String) -> String {
    var out = ""
    var escaped = false
    for ch in markdown {
        if escaped {
            out.append(ch)
            escaped = false
        } else if ch == "\\" {
            escaped = true
        } else if ch != "*" {
            out.append(ch)
        }
    }
    return out
}

/// How to Play: the contents, or the chapter being read. `close` puts it away.
struct GuideView: View {
    let close: () -> Void
    /// Opened by a link: the chapter it is for, and the heading in it to start at. Back returns to the link.
    var opensAt: String?
    var heading: String?
    @State private var book = GuideBook.bundled()
    /// The chapter open, by index; nil shows the contents.
    @State private var reading: Int?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            if let book, let at = reading, book.chapters.indices.contains(at) {
                GuideChapterPage(book: book, at: at, back: { reading = nil }, open: { reading = $0 }, close: close)
                    .id(at)
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
            } else if let book, let at = book.chapters.firstIndex(where: { $0.id == opensAt }) {
                GuideChapterPage(book: book, at: at, heading: heading, back: close, open: { reading = $0 }, close: close)
            } else {
                contents
                    .transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.22), value: reading)
    }

    private var contents: some View {
        PageFrame(title: "How to Play", dismiss: .close, showsDock: book?.chapters.isEmpty == false, onBack: close) {
            if let book {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(book.chapters.enumerated()), id: \.element.id) { index, chapter in
                        if index > 0 { RowSeparator() }
                        Button {
                            Feel.select()
                            reading = index
                        } label: {
                            HStack(spacing: 12) {
                                Text("\(index + 1)")
                                    .font(Atlas.number(15))
                                    .foregroundColor(Atlas.muted)
                                    .frame(width: 22, alignment: .trailing)
                                Text(chapter.label)
                                    .font(Atlas.body(16))
                                    .foregroundColor(Atlas.ink)
                                Spacer(minLength: 8)
                                Image(systemName: "chevron.right")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundColor(Atlas.muted)
                            }
                            .padding(.horizontal, 12)
                            .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(RowStyle())
                    }
                }
                .rowGroup()
            } else {
                Text("How to Play could not be opened.")
                    .font(Atlas.body(16))
                    .foregroundColor(Atlas.bad)
            }
        } dock: {
            // The page's one call to action: read from the start.
            Button {
                Feel.select()
                reading = 0
            } label: {
                Text("Start reading")
                    .frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

/// One chapter: its blocks, then Next chapter in the bottom-right slot (Done on the last).
struct GuideChapterPage: View {
    let book: GuideBook
    let at: Int
    /// The heading to start at; nil starts at the top.
    var heading: String?
    let back: () -> Void
    let open: (Int) -> Void
    let close: () -> Void

    private var chapter: GuideChapter { book.chapters[at] }
    private var next: GuideChapter? { book.chapters.indices.contains(at + 1) ? book.chapters[at + 1] : nil }

    var body: some View {
        ScrollViewReader { proxy in
            page.onAppear {
                guard let heading,
                      let start = chapter.blocks.firstIndex(where: { $0.k == "h" && guidePlain($0.t) == heading }) else { return }
                // Once the page is laid out: before that there is nothing to scroll.
                DispatchQueue.main.async { proxy.scrollTo(start, anchor: .top) }
            }
        }
    }

    private var page: some View {
        PageFrame(
            title: chapter.label,
            kicker: "Chapter \(at + 1) of \(book.chapters.count)",
            onBack: back
        ) {
            ForEach(Array(chapter.blocks.enumerated()), id: \.offset) { _, block in
                GuideBlockView(block: block)
            }
        } dock: {
            Button {
                Feel.select()
                if next != nil { open(at + 1) } else { close() }
            } label: {
                Text(next.map { "Next: \($0.label)" } ?? "Done")
                    .frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

/// One block of a chapter.
struct GuideBlockView: View {
    let block: GuideBlock

    var body: some View {
        switch block.k {
        case "h":
            SectionHeading(title: guidePlain(block.t))
                .padding(.top, 6)
        case "h4", "dt":
            Text(guidePlain(block.t))
                .font(Atlas.strong(16))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(block.k == "h4" ? .isHeader : [])
        case "li":
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text("•")
                    .foregroundColor(Atlas.muted)
                    .accessibilityHidden(true)
                paragraph(block.t)
            }
        case "dd":
            paragraph(block.t)
                .padding(.leading, 12)
                .padding(.top, -10)
        case "q":
            Text(guidePlain(block.t))
                .font(Atlas.quote(20))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.leading, 12)
                .overlay(Rectangle().fill(Atlas.rule).frame(width: 2), alignment: .leading)
        case "row":
            guideText(block.t, 14)
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
        default:
            paragraph(block.t)
        }
    }

    private func paragraph(_ text: String) -> some View {
        guideText(text, 16)
            .foregroundColor(Atlas.ink)
            .lineSpacing(3)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}
