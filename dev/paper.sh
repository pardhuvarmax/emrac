#!/bin/sh
# Builds the technical paper (paper/emrac.tex) with XeLaTeX, the way .github/workflows/paper.yml does.
#
#   dev/paper.sh           dark, the website's theme -> paper/Emrac-Technical-Document.pdf (the published file)
#   dev/paper.sh --light   light, for printing        -> paper/Emrac-Technical-Document-light.pdf (also published)
#
# The date is fixed to that of the last commit that changed the sources, so the same sources give the
# same PDF, byte for byte. Needs xelatex, latexmk and the fonts Inter, Inter Display, DejaVu Sans Mono.
set -eu
cd "$(dirname "$0")/../paper"
epoch=$(git log -1 --format=%ct -- . ':!*.pdf' ':!cover.png' 2>/dev/null || true)
export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-${epoch:-0}} FORCE_SOURCE_DATE=1
mkdir -p build
if [ "${1:-}" = "--light" ]; then
    latexmk -xelatex -interaction=nonstopmode -halt-on-error -outdir=build \
        -jobname=emrac-light '-usepretex=\def\emraclight{}' emrac.tex
    cp build/emrac-light.pdf Emrac-Technical-Document-light.pdf
    echo "wrote paper/Emrac-Technical-Document-light.pdf"
else
    latexmk -xelatex -interaction=nonstopmode -halt-on-error -outdir=build emrac.tex
    cp build/emrac.pdf Emrac-Technical-Document.pdf
    echo "wrote paper/Emrac-Technical-Document.pdf"
fi
