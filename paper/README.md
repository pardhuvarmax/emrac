# Emrac Technical Document (LaTeX)

*Layered Client-Side Defenses Against Software Supply-Chain Attacks in Arch Linux and the Arch User Repository Ecosystem*: the threat model, design, implementation, verification and evaluation of Emrac, about 78 pages.

The source of the technical paper, published as a page at <https://pardhuvarmax.github.io/emrac/paper.html>, with the PDF at
<https://pardhuvarmax.github.io/emrac/paper/Emrac-Technical-Document.pdf>.

**To change the paper, edit the `.tex` files and push.** The workflow `.github/workflows/paper.yml`
compiles it (dark and light), rewrites the page (`paper.html`, from the abstract, chapter titles and
title-page details in the `.tex` files) and the cover image, and commits what changed; nothing else is needed. To build it yourself:

    dev/paper.sh                      # dark, Arch-blue (the website theme) -> paper/Emrac-Technical-Document.pdf
    dev/paper.sh --light              # light, for printing -> paper/Emrac-Technical-Document-light.pdf (also published)
    python3 dev/paper-page.py         # the page, paper.html, written from the .tex files and the PDF

It needs XeLaTeX (TeX Live: `texlive-xetex`, `texlive-latexextra`, `texlive-pictures`,
`texlive-binextra`, `texlive-mathscience` for the algorithms) and the fonts Inter and Inter Display (`inter-font` on Arch) and DejaVu Sans Mono.

- `emrac.tex` is the main file; `ch01` to `ch18` and `references.tex` are the chapters, `appA` to `appD` the appendices (commands, configuration, state-file formats, glossary).
- `emrac-style.sty` holds the colours from the website's Arch-blue theme (dark, or light with `\emraclight`), the headings, boxes, code and terminal blocks, the figure palette, pgfplots and algorithm styles.
- `figs/` holds the logo and links to the screenshots in `assets/screenshots/parts/`, so they are stored once.

The build is reproducible: it uses the date of the last commit that touched the sources, so the same
sources give the same PDF byte for byte, and the workflow commits only when the PDF changed. The
numbers and dates on the title page and in the evaluation chapter describe a release (r4 at the time of
writing); update them in the `.tex` files when a release makes them old.
