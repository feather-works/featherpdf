# FeatherPDF

[![Discord](https://img.shields.io/badge/Discord-Maragon.Dev-5865F2?logo=discord&logoColor=white)](https://discord.gg/b4Epb4eSSH)

**The PDF editor of the FeatherWorks suite · version 0.3.3**

The interface is in English, Portuguese and Spanish: it follows the system language, and Settings ▸ Language changes it on the spot.

## Download

[![Get it from the Snap Store](https://snapcraft.io/static/images/badges/en/snap-store-black.svg)](https://snapcraft.io/featherpdf)
[![Download FeatherPDF](https://a.fsdn.com/con/app/sf-download-button)](https://sourceforge.net/projects/featherpdf/)

| System | File | How to install |
|---|---|---|
| **Windows 10/11** | [FeatherPDF-windows-x64.exe](https://github.com/feather-works/featherpdf/releases/latest/download/FeatherPDF-windows-x64.exe) | run the installer; or use the [portable zip](https://github.com/feather-works/featherpdf/releases/latest/download/FeatherPDF-windows-x64-portatil.zip) |
| **Linux** (Snap Store) | [snapcraft.io/featherpdf](https://snapcraft.io/featherpdf) | `sudo snap install featherpdf` (updates by itself) |
| **Linux** (Ubuntu, Debian, Mint…) | [featherpdf-linux-amd64.deb](https://github.com/feather-works/featherpdf/releases/latest/download/featherpdf-linux-amd64.deb) | in the folder where it was saved: `cd ~/Downloads && sudo apt install ./featherpdf-linux-amd64.deb` (from another folder apt says *unsupported file*) |
| **Linux** (any distribution) | [featherpdf-linux-x86_64.tar.gz](https://github.com/feather-works/featherpdf/releases/latest/download/featherpdf-linux-x86_64.tar.gz) | extract it and run `./instalar.sh` |

Every version and the `SHA256SUMS` are on the [releases page](https://github.com/feather-works/featherpdf/releases). FeatherPDF is also on [SourceForge](https://sourceforge.net/projects/featherpdf/).

### New in 0.3.3

- **Memory:** scrolling a large PDF takes about half the memory, and each Ctrl+Z step keeps only what changed instead of a copy of the PDF (300 pages, 5 edits: +172 MB → about +80 MB).
- **Faster panels:** Comments and Bookmarks stay fast in PDFs with thousands of them.
- **Small windows:** the ribbon no longer has a scroll bar (a group that does not fit becomes a button that opens it below), and the dialog buttons are always in view; the scroll bar no longer covers the panel fields.
- **Password-protected PDFs:** opening one with no document open now shows the password box (nothing appeared before).
- **Dates:** comments, properties, versions and signatures show the computer's time instead of UTC.
- **Search without accents:** recent files, commands, tools and comments (*relatorio* finds *Relatório*).
- **Send feedback…** in the Menu and in About opens a draft in your e-mail or on GitHub; nothing is sent by itself.

### New in 0.3.2

- **Page by page:** the mouse wheel scrolls smoothly inside a page taller than the screen and turns the page at its bottom or top (going up, the previous page shows from its end); ← / → turn the page in page-by-page and two-page views.
- **Getting around:** Ctrl+G also works in reading mode and in presentations, and takes the page's name in the logical numbering (iv, A-3) as well as its number; Home / End go to the first / last page; in a presentation, type a page number and press Enter to jump there.
- **Damaged PDFs:** a PDF cut short, with a broken object table or with a wrong stream length now opens recovered, as in Acrobat; Ctrl+S then asks for another name, so the original is never overwritten; one that cannot be recovered says so clearly. Batch workflows list the files they recovered.
- **Search:** the Ctrl+F matches can be saved as a PDF (the term, the count and each line with its page), ready to print or send; *Variations* respects *Match case* and *Accents*.
- **Memory:** text boxes in the same style share one font instead of adding one each (300 pages with 30 text boxes each: 9,004 fonts → 5, and each Ctrl+Z step 270 → 22 MB); the undo limit now counts the whole copy; page thumbnails leave memory outside the Pages tab and the Thumbnails panel.

### New in 0.3.1

- **Text editing:** the editing box now uses the line's own font (or one with the same measurements), so the letters no longer change when you click to edit; a rotated line that would need a computer font is refused with a clear message instead of being laid flat.
- **Comments from other programs:** comments saved without a drawing (Okular, pdf-lib, scripts) now show up instead of staying invisible: shapes, lines and arrows, ink, highlights, text boxes, notes, insert marks, stamps and attachments. A *Not approved* stamp is red, not green.
- **Rotated pages:** text boxes, stamps and notes stand upright on a rotated page.
- **Safer redaction:** the redacted text also leaves page labels, named destinations (links keep working) and form field names and tooltips.
- **Forms:** a checkbox or radio button with no drawing gets its mark when checked or flattened, and checking one radio button no longer turns on the whole group in other readers; moving, deleting or inserting pages drops the LiveCycle (XFA) copy, so Acrobat no longer shows fields on the wrong page.
- **Files:** batch workflows (Split included) refuse to overwrite a PDF open in a tab; a PDF regenerated in place by LaTeX/Typst or on a removed USB stick no longer crashes the viewer; old 40-bit protected PDFs no longer report restrictions they cannot have.
- **PDF/A:** an e-invoice (Factur-X / ZUGFeRD) stays an invoice after PDF/A conversion, and the metadata stays valid.

### New in 0.3.0

- **Quick marks:** *Fill and sign ▸ Quick marks* puts a check, cross, dot or today's date with one click per box; the tool stays on for the next box.
- **Getting around:** Ctrl+G jumps to a page number; Alt+← / Alt+→ go back and forward between jumps (links, bookmarks, search); Alt+↓ / Alt+↑ go to the next / previous page with a comment; clicking a bookmark, a contents link or a named destination scrolls to that spot on the page, not just to the page.
- **Views:** *Page by page* (one page on screen, the mouse wheel turns pages) and *Two with cover* (page 1 alone, then 2-3, 4-5, like a book).
- **Tabs:** Ctrl+Shift+T reopens the last closed tab, Ctrl+Shift+Tab goes to the previous one, and *Settings ▸ Documents ▸ Reopen tabs* (off by default) brings back the PDFs that were open when FeatherPDF was closed. *Menu ▸ Open the file's folder*.
- **Pages:** *Reverse order* (scans fed last-to-first) and *Select blank pages* (scanned blanks too, to check and delete); batch workflows also remove scanned blank pages. Right-click a page ▸ *Copy page as an image*.
- **Fonts:** the *Font* list in the Edit tab also has the computer's OpenType (.otf) fonts, embedded like the TrueType ones.
- **Read aloud:** Brazilian voice, whole paragraphs instead of PDF lines, goes on to the next page by itself, and prefers RHVoice when it is installed.
- **Safer redaction:** a box drawn over text in Helvetica, Arial, Times or Courier with no width table (bank slips, statements) now really removes the text; search and *Find CPF* also look inside letterheads, stamps and imported pages; the redacted text also leaves the document properties (Author, Creator…) and comment authors; redacting a text selection covers the real letters.
- **Passwords and signatures:** removing or changing a protected PDF's restrictions asks for the owner password; PDF/A export of a password-protected file is refused (it came out without the password); batch workflows keep a file's restrictions; typed passwords never show in the F12 console.
- **Saving:** Ctrl+S no longer overwrites a file another program or window changed after it was opened; extracting pages, copies and exports refuse a file open in a tab; *Embed fonts* now counts as a change to save; *Compress* in place leaves the original when the result is not smaller.
- **Forms:** *Flatten* keeps filled-in values that had no drawing (forms filled by websites, pypdf, pdftk); same-name checkboxes (M / F) mark only the clicked one; filling a form also updates what Acrobat shows in LiveCycle (XFA) forms; fields follow their rotation, alignment and comb boxes; merging two copies of a form keeps each total adding its own fields; importing data reads Excel's CSV with accents.
- **Editing:** editing text in a Word or LaTeX PDF no longer drops letters the embedded font lacks (they go in Helvetica); a line with a bold, colored or raised word in the middle is not flattened silently; *Bring to front / Send to back* keeps a line's color; brightness/contrast keeps inverted scans as they were.
- **Comments:** editing a comment shows the new text in Acrobat too; deleting one removes all its replies; a text box grows to fit its text.
- **PDF/A, merging and compression:** PDF/A keeps filled-in values, drops hidden fields instead of showing them and keeps Keywords and Creator; merging keeps the other file's layers (a hidden layer stays hidden) and form settings; transparency in images stays sharp after *Compress*.

### New in 0.2.0

- **Accessibility check:** Optimize ▸ *Accessibility* (or *Screen reader* in Preflight) lists what a screen reader needs and the PDF lacks: tags, language, title, real text (not scanned), alternate text for figures, descriptions for fields and links, tab order and bookmarks, with the pages of each problem.
- **Accessibility fixes from the same panel:** *Create tags* on an untagged PDF (paragraphs and figures in reading order), set the document language, show the title in the reader's window, Tab follows the structure, describe figures and form fields one by one, describe every link by where it goes, and *Save report* as a text file.
- **Text:** new text with letters Helvetica lacks (→, ≥, Greek, ✓) goes in with a font from your computer that has them, still copyable and searchable; *Italic* and *Underline* next to *Bold* when inserting text; *Lines further apart / closer together* on the chosen lines; editing a line with letters its embedded font lacks keeps the same font family (taken from your computer) instead of switching to Helvetica, and a line edited to include letters not even Helvetica has is rewritten with a computer font in the same place, size and color.
- **Copy and paste:** Ctrl+C on an image chosen with *Select* copies its original pixels; on chosen text lines, their text. *File ▸ New from clipboard* makes a PDF from the copied image or text.
- **Comments:** *Rectangle*, *Ellipse*, *Line*, *Arrow*, *Polygon*, *Polyline* and *Cloud* as review comments (listed, recolored and deleted like the others); change the color of a comment already on the page (and the thickness of a freehand drawing); *Insert* puts a caret (^) with suggested text without striking anything.
- **Forms and signing:** *Print ▸ Form ▸ Fields only* prints just the filled-in values, to fill a form already on paper; *List box* field (options in view); *Button* field that clears the form or prints (it works in Acrobat too); field *Mask* for any format (9 digit, A letter, O letter or digit, X any), also understood by Acrobat; *Initial every page* puts your signature, small, in the bottom-right corner of each page.
- **Scans:** OCR, *Convert ▸ Straighten* and batch workflows level a crooked scan (up to 6°, text layer included); *Remove specks* erases loose scanner dots (full stops and i dots stay). Clean background, clean notebook and remove specks only touch full-page scans, never charts or logos.
- **Reading:** reading mode keeps A−/A+ and Dark page at hand, *Flowing text* shows the page text as paragraphs at any size (reflow), and *Read aloud* has the system voice read the page (speech-dispatcher or espeak-ng on Linux, `say` on macOS, the Windows voice on Windows).
- **Bookmarks and attachments:** the Bookmarks panel can build the whole outline from the headings (each bookmark points at its heading); the Attachments panel also lists files inside paperclip comments, and *Comment ▸ Attachment* adds one; a PDF attachment opens in a new tab.
- **Forms:** fields can be nudged, duplicated and deleted from the Rules and Tab panel.
- **Tags:** *Create tags* also marks headings (by text size), bulleted and numbered lists, and form fields.
- **Compress and PDF/A:** cleanup also removes editor private data and alternate images; colour scans with no real colour are stored in grayscale (blue ink and stamps stay in colour; a switch in the Compress window turns it off); old LZW streams become Flate. *Convert ▸ PDF/A* also makes PDF/A-3b (keeps attachments, such as an invoice XML) and embeds missing fonts from your computer first.
- **Search, compare and versions:** *Variations* in the search bar (Ctrl+F) finds plural, feminine and conjugated forms; *Compare* shows replaced text as one *Changed* card with before and after, and *Report PDF…* saves every change with its page; *Versions ▸ Compare* shows what changed since a signed version in one step, also in password-protected files.
- **Security and signatures:** the password window sets *Edit the content*, *Insert, rotate and delete pages* and screen-reader access separately; the signature check shows the signer certificate's validity and warns when it has expired.
- **Text found in more PDFs:** files whose fonts are stored once for all pages (common in older generators) showed no text to search, copy or export, and object editing missed their fonts and images; they now work, and redaction also replaces the images under the box in them.
- **More:** Document properties (Ctrl+D) show the XMP metadata; redaction color (black, white, gray) and ready codes (Personal data, Confidential, Classified); *Remove* takes off the watermark FeatherPDF added; *Bates numbering* block in batch workflows, continuing from file to file across a folder, a *Suffix* field in the Bates window (PROC-000001-A), and *Remove Bates numbering* there takes it off (page numbers stay); *Page boxes ▸ Sheet (MediaBox)* trims or adds paper. *Booklet order* (Pages tab) arranges the pages for a folded booklet: print 2 per sheet, double-sided on the short edge. *Pages ▸ Background* paints a light colour beneath the chosen pages (applying again changes it; Remove takes it off). The watermark can also be an image (a logo, centred and translucent) and can go *behind the content*, so the text stays crisp on top. Applying a watermark again updates the one already there.

### New in 0.1.11

- **Search in a folder:** in the search bar (Ctrl+F), *Search in a folder…* looks for the term in every PDF of a folder and its subfolders and lists file, page and line; a click opens the file on that page.
- **Search ignores accents:** "acao" finds "ação" (also in PDFs made on a Mac); tick *Accents* in the search bar to tell them apart.
- **Links to other PDFs:** Insert ▸ Link accepts `other.pdf#3` (or pick the file with the folder button); clicking it opens that PDF on page 3. `other.pdf#Chapter 2` goes to a named destination there instead. Only PDFs open, never programs.
- **Link outline and area:** in the Links panel, the pencil now also sets a visible outline (solid, dashed or underline, in five colors) and lets you redraw the clickable area.
- **Named destinations:** the Links panel lists them, creates one on the current page, moves one to the current page or deletes it; links that point to the name follow along.
- **Messages in your language:** error messages from inside the PDF engine now also show in English and Spanish.
- **The view rotation is remembered:** a file you left rotated on screen opens rotated again.
- **Recent files in your time zone:** a file opened in the evening no longer shows as "yesterday".

### New in 0.1.10

- **English and Spanish:** the whole interface, dialogs and the F12 console included, in English, Portuguese or Spanish; it follows the system language and Settings ▸ Language switches it without restarting.
- **Automatic recovery:** every minute, the open documents with unsaved changes are copied aside; if the app or the computer goes down, the next start brings them back as "(recovered)".
- **Text becomes PDF:** open or drop a `.txt` and it becomes an A4 PDF with the running text (also when merging files and in workflows); the converted image or text already comes with the file name to save.
- **Comment summary as PDF:** in the Comments panel, *Summary PDF…* makes a PDF with every comment (page, author, date, status and replies) to print or send.
- **Safer redaction:** "Also remove metadata" now also removes the XMP of pages and images and the EXIF of photos (camera, GPS), like Clean and sanitize; before, only the document's own metadata went.
- **Compress removes broken links and bookmarks:** with cleanup on, a link or bookmark that points to a page that no longer exists (left over from pages deleted in another program) is removed; links to websites and bookmarks that only group others stay.
- **Sanitize removes embedded video, sound and 3D** together with attachments (the media file travels inside the PDF).
- **Auto-scroll** (View, or Ctrl+Shift+H): the document scrolls down by itself so you can read without the mouse; ↓ speeds up, ↑ slows down, Esc stops.
- **No frozen window on large PDFs:** search (Ctrl+F), redact, password-protect, attach a file, copy and cut pages and send to FeatherDocs run in the background; if you edit the document meanwhile, nothing you did is lost.
- **PDF to Word:** punctuation right after a link or another text piece no longer gets a space before it.
- **Signature without the network:** "Include computer details" now writes only the MAC address and the PC name; the public IP used to be fetched over plain HTTP. FeatherPDF no longer opens any internet connection.
- **Safer signing and redaction:** a visible signature always lands on the chosen page; redaction also removes the title from the document's XMP when another program escaped quotes in it; PDF/A and form data export no longer write invalid XML from odd characters.

### New in 0.1.9

- **Rotate the view:** Ctrl+Shift+= and Ctrl+Shift+- (or the rotate button in the footer) turn the page on screen in 90° steps, to read a sideways plan or table; the file does not change. Fields, comments, search, measurements and selection follow the rotation.
- **Dates in form fields like in Acrobat:** a field with a date format (`AFDate_FormatEx`) accepts "5/3/85", "05032026" or "5 março 2026" and stores it in the field's format ("05/03/1985", "2026-03-05", "mar 5, 2026"…); a date that does not exist (31/02) is refused with the right format in the warning, and the calendar reads and writes the same format.
- **Less memory after closing:** closing a PDF gives back to the system the images kept for faster drawing (up to 256 MB) and everything that belonged only to that document; on a 134-page manual with photos, the app goes from 232 MB back to 28 MB.

### New in 0.1.8

- **New start screen:** "Continue where you left off" with the page you were on, tools in tiles and recent files as cards with the cover of page 1.
- **Nicer dark theme:** warm graphite instead of near-black gray, thinner icons and a readable red; a dark page also darkens logos on white and scanned pages.
- **Confirmation on save:** exporting ends on a "Done!" screen with Open file and Open folder; split, extract, compress, attachments and the other tools show a "Saved" card with the same buttons.
- **Presentation mode (F5):** one page at a time in full screen; arrows, space or Page Down move on, Esc returns as it was. Ctrl+J merges files.
- **Safer, without losing files:** Ctrl+Z after Save as, the same PDF in two tabs, removing the password and saving over a signed original no longer lose anything; redaction erases a letter that is half covered, fields, comments and XFA; field scripts run in a separate process, with a time limit.
- **Faster on large PDFs:** OCR off the window thread and without duplicated text, less memory with many pages, merging keeps bookmarks and links.

### New in 0.1.7

- **Opens on computers with old graphics cards:** on cards without usable Vulkan/OpenGL (Intel HD 4000, for example) FeatherPDF closed at start; now the window opens drawn by the CPU. If the card fails while the app is open, the windows move to the CPU instead of the app closing.
- **No internet:** FeatherPDF no longer touches the network; the new-version notice and the OCR model download are gone (the built-in Latin OCR stays).
- **Pages:** copy, cut and paste pages (also between open PDFs) and logical page numbers (i, ii… in the preface, A-1…).
- **Bookmarks and links:** create, rename, move and delete bookmarks; a page Links panel to change or remove the target of each link.
- **Forms:** required, read-only and default value for fields.
- **Attachments, images and zoom:** attach a file to the PDF (and remove one); rotate an image 90°; zoom to an area (drag a rectangle and it fills the screen).
- **Safer with odd PDFs:** a malicious PDF no longer crashes the app (compression bomb, huge field formula); redaction no longer lands on the wrong page after editing and also removes the alternative text of tags; compress and split keep the password.
- **More:** paper size when printing (A4, Letter, Legal, A3, A5), extract the photos of a PDF, comment opacity, editable and removable header and footer, search also in fields and attachments.

### New in 0.1.6

- **Document properties (Ctrl+D):** editable title, author, subject and keywords (accents work, Ctrl+Z undoes), plus file, size, pages, PDF version, dates and the producing program, as in Acrobat.
- **TIFF becomes PDF:** open, drop, Images to PDF and Merge accept `.tif`/`.tiff` from the scanner; each TIFF page becomes a page (black and white/fax, LZW, JPEG, gray, color, CMYK).
- **Edit a comment:** Comments ▸ Edit changes the text of an existing note, markup or text box; the text box is redrawn on the page.
- **Default PDF reader:** Settings ▸ Make default reader (on Linux through the system; on Windows it shows up in Default apps).
- **Open large PDFs with less memory:** the file is read straight from disk, without a whole copy in memory (#2).
- **More:** Split and Extract pages on the start screen; bank slips with junk before `%PDF-` open as in Acrobat; recent files with odd names come back whole.

### New in 0.1.5

- **Measurements match the plan:** the scale CAD programs write into the PDF is now read also when it has no unit, and the distance factor is applied correctly. On a lot plan, the measured sides now match the dimensions.
- **Move the points of a measurement:** with a Measure tool on, drag a point of a finished measurement to adjust it; the value updates at once.
- **Measure on large plans without freezing:** the snap reads the drawing's corners once and only searches near the mouse (a plan with 375 thousand vertices became light to zoom).
- **Save without freezing:** saving and preparing the PDF drawing run in the background; editing during the save is not lost.
- **Zoom:** you can type the zoom, there is a "Height" button, and zooming at the mouse no longer jumps when a small page starts to fill the screen.
- **More:** export a page range, BMP and GIF; paste an image or text from the clipboard; Sanitize can remove comments; "Clean notebook page" leaves photos and logos alone.

## How it works

A native editor in **Rust + pelicano**. The page is shown as the real PDF (text, images and graphics), and the
document stays vector for editing and saving. Display uses **Hayro 0.8**, a rasterizer written in Rust, so neither
PDFium nor MuPDF has to be installed.

| Crate | Job |
|---|---|
| `featherpdf-core` | PDF objects through `lopdf`: text extraction, rotation, deletion, limited text replacement, forms, redaction, serialization. **No IO or interface dependency.** |
| `featherpdf-io` | between core, the suite libraries and rendering: create, open, save, render a page, convert to and from other formats. |
| `featherpdf-ocr` | local OCR with a built-in Latin model; nothing is downloaded. |
| `featherpdf-pelicano` | window, navigation, zoom and editing commands; no PDF parser or codec of its own. |
| `feather-io` | bounded reads and atomic writes shared by the suite; macros sandbox (`feather-macros`). |
| `feather-draw`, `feather-shapes` | the vector A4 scene used to create documents, and shapes. |
| `feather-ui` | theme, title bar, ribbon, F1 help, shortcuts and windows. |
| `hayro` | turns existing PDFs into pixels for the screen (it never changes the file). |

**Important:** the rasterized preview is only what the window shows. The saved PDF is **not** a screenshot; its
vectors and objects stay in the document.

## Features

- Open PDF files up to **2 GB**, mapped from disk (not copied into memory).
- Zoom from **25% to 800%**, page navigation, side panel, text view.
- Rotate pages in 90° steps and delete pages (keeping at least one); copy, cut and paste pages.
- Replace text when the stream and the font allow it; insert text, images, drawings and equations; comments and markup.
- Forms: create, fill, calculated fields, import and export data.
- Local OCR. FeatherPDF never touches the internet.
- Redaction that removes the content from the file; cleanup of JavaScript, attachments and metadata; passwords
  (AES-256/AES-128) and PAdES digital signatures with an A1 certificate.
- Accessibility check and fixes (tags, language, title, descriptions, tab order); compare two versions; measure
  distance, area and angle; bookmarks, links, layers, attachments.
- JavaScript in the suite's macro sandbox (no files, no network).
- Convert: FeatherSheet/Excel, Word/ODT, PowerPoint, PDF/A, text, Markdown, HTML and images.
- Print through CUPS (`lp`) on Linux and the system printer on Windows; fields only, several pages per sheet, grayscale, two-sided.
- *Menu ▸ Send feedback…* opens an email or GitHub draft for you to check and send; no telemetry, nothing is sent by itself.
- **Atomic** saving: written to a temporary file and renamed only when the operation ends without error; symbolic
  links and the existing file's permissions are kept.
- Heavy rendering off the window thread; stale results are dropped when the page, document or zoom change.

## Commands

```bash
cargo run -p featherpdf-pelicano
cargo check --workspace --all-targets
cargo test --workspace
```

pelicano comes from crates.io and the suite libraries from git tags; the `[patch]` in `Cargo.toml` only swaps hayro
for the copy in `vendor/`.

## Limits

This is **not yet an editor with 100% of the features**. Text replacement is partial. Rare fonts and complex graphic
effects may not render correctly in Hayro. Editing a signed PDF and saving rewrites the whole file, so the old
signatures stop being valid (Ctrl+S refuses to save over a signed original). The verifier checks integrity, not
identity: the chain up to a trusted certificate authority is not validated.

Rendering is limited to **20 million pixels per page**, so no unbounded buffers are created. The original file is
never rasterized or covered automatically.

**Validation:** `cargo test --workspace` covers core, io, OCR and the interface logic; the interface itself is checked by hand.

License: GPL-3.0.
