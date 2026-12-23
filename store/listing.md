# Ornament Jar: store listing

Everything a Google Play (or App Store) listing asks for, in English and
Arabic. The images are in this folder:

| File | What it is | Size |
|---|---|---|
| `icon-512.png` | Google Play hi-res icon | 512 x 512 |
| `ios-icon-1024.png` | App Store icon | 1024 x 1024 |
| `feature-graphic.png` | Google Play feature graphic | 1024 x 500 |
| `screenshots/1-play.png` … `5-settings.png` | phone screenshots | 540 x 960 |
| `../android/res/mipmap-*/ic_launcher.png` | launcher icons, built into the APK | 48 to 192 |

All of it is drawn by the game's own code (`examples/store_assets.rs`, the
`--screen feature` mode and `--shot`). Nothing comes from another game or a
stock library. To redraw everything after an art change, see the README's
"Store assets" section.

Play accepts these screenshots (each side at least 320 px, ratio 1:2 or less
extreme). For a chance of being featured, Google asks for screenshots at
least 1080 px on the short side; this PC's 1080-pixel-high screen cannot fit
a window that size, so take those on a phone or a larger monitor.

---

## English

**App name** (30 characters at most)
Ornament Jar

**Short description** (80 at most)
Drop ornaments, merge matching pairs, and make the golden star.

**Full description**

Drop festive ornaments into a glass jar. When two of the same kind touch,
they merge into the next, bigger one: red bauble, gold bell, blue bauble,
silver bauble, green bauble, candy orb, plum glass, snow globe, and the
golden star. Merge two golden stars for a big bonus.

Plan each drop, because the jar fills up. If ornaments stay above the line
for too long, the jar overflows and the run ends.

- One-finger play: drag to aim, release to drop
- Real physics: ornaments roll, stack and settle
- Every ornament has its own pattern, not just its own colour
- Plays fully offline
- Your run is saved: leave any time and continue later
- English and Arabic
- Sound effects, music and vibration can each be turned off

Free, with no ads and no in-app purchases.

**Category:** Games › Puzzle
**Tags to pick:** Casual, Single player, Offline, Stylized

---

## العربية

**اسم التطبيق**
جرة الزينة

**الوصف المختصر**
أسقط الزينة، وادمج كل قطعتين متماثلتين، واصنع النجمة الذهبية.

**الوصف الكامل**

أسقط زينة الأعياد في جرة زجاجية. عندما تتلامس قطعتان من النوع نفسه
تندمجان في قطعة أكبر: كرة حمراء، جرس ذهبي، كرة زرقاء، كرة فضية، كرة خضراء،
كرة الحلوى، زجاج البرقوق، كرة الثلج، ثم النجمة الذهبية. ادمج نجمتين ذهبيتين
لتحصل على مكافأة كبيرة.

خطط لكل إسقاط، فالجرة تمتلئ. إذا بقيت الزينة فوق الخط مدة طويلة تفيض الجرة
وتنتهي الجولة.

- اللعب بإصبع واحد: اسحب للتصويب ثم اترك للإسقاط
- فيزياء حقيقية: الزينة تتدحرج وتتكدس وتستقر
- لكل قطعة نقشها الخاص، لا لونها فقط
- تعمل دون اتصال بالإنترنت
- تُحفظ جولتك: اخرج متى شئت وتابع لاحقا
- العربية والإنجليزية
- يمكن إيقاف المؤثرات الصوتية والموسيقى والاهتزاز كل على حدة

مجانية، بلا إعلانات وبلا مشتريات داخل التطبيق.

Have a native Arabic speaker check this text and the in-game Arabic before
release; it has not been reviewed.

---

## Play Console answers

**Ads:** No, the app contains no ads.

**In-app purchases:** None.

**Target audience:** suitable for all ages. Without ads or data collection,
including children under 13 is simpler, but Google's Families policy still
asks for extra declarations if you do.

**Content rating questionnaire:** no violence, no fear, no sexual content,
no gambling, no user-to-user communication, no location sharing. Expect the
lowest rating in each region (Everyone / PEGI 3).

**Data safety:** no data collected, no data shared. The game's own data
(best score, settings, saved run) stays on the device and is never sent
anywhere; the app has no internet permission.

**Privacy policy URL:** host `privacy-policy.md` as a web page somewhere
public (for example the GitHub repository's page for that file) and give
its address. Play asks for one even for apps that collect nothing.

**App access:** no login; all features available without special access.

**Ads code:** the ad stub from Milestone 3 is still in the source, switched
off. If you ever turn ads on (`--features ads`), these answers and the
privacy policy must change.
