# Korean font resource

Noto Sans KR variable font from the Google Fonts repository:
https://github.com/google/fonts/tree/main/ofl/notosanskr

Downloaded on 2026-10-13. The adjacent OFL.txt is the upstream SIL Open Font License.
The font is embedded in the Rust application so Korean text does not depend on an OS font installation.

The upstream variable font has a default weight of 100. `NotoSansKR-Regular.ttf`
is a static weight-400 instance derived with fontTools.varLib.instancer. The
application embeds that instance for readable native controls; the original
variable font remains as its source. Both remain under the adjacent OFL license.

`NotoSansKR-SemiBold.ttf` is a static weight-600 instance derived from the same
variable font on 2026-12-07 with fontTools 4.57.0:
`python -m fontTools varLib.instancer NotoSansKR.ttf wght=600`. The application
embeds it for titles and headings, because the UI toolkit cannot synthesize a
heavier weight from the regular instance. It remains under the same OFL license.
