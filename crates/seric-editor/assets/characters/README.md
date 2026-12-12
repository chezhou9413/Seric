# 内置案例模板

在首页「项目与案例」中打开标有「内置演示」的案例。可在时间轴暂停、逐帧查看或切换动作，用「另存为」保存编辑后的工程。

| 案例模板 | 开场动作 | 演示内容 |
| --- | --- | --- |
| 立绘物理与表情 | WaveHello | 观察 forearm_R 和 wrist_R 如何先后托起掌心，游鱼随后上浮。切换到 HappyNod 查看闭眼、点头和发梢回摆。 |
| 换装与属性驱动 | CastSpell | 星盘在 1.37 秒升至最高点。在「约束」中叠加「金冠礼帽」与「绯红礼装」，水平拖动 ctrl_mood 调整头部角度。 |
| 跃起挥斩 | 跃起挥斩 | 0.28 秒下蹲，0.56 秒收腿，1.02 至 1.04 秒双脚先后着地。切换「炽焰赤刃」查看配色。 |
| 双足行走与奔跑 | Run | 切换到 Walk，对比脚掌着地和离地的角度，观察围巾、邮包与羽饰的摆动。 |
| 鲤鱼旗蒙皮 | Gust | 对比 Wave 和 Gust，查看 seg_1 到 seg_3 的角度与 soft_ribbon 的权重。 |

「基础变换」提供锦鲤和一段 Idle 动画。[教学沙箱](../../../../tutorials/README.md)按课程保留待绑定的双脚 IK、待刷权重的网格或待添加的物理约束。

## 装配与资源

两套全身立绘采用 1024 × 1536 的原画坐标。每 16 像素划分一格，分件共用接缝处的坐标和权重。头部、手腕、发梢和披风的关节见 [立绘骨架](../../src/app/templates/portraits.rs) 和 [网格分区](../../src/app/templates/portrait_parts.rs)。闭眼帧仅取眼部。校准换装时需保留画幅和关节位置。

动作案例按素材长宽比缩放，从肩、肘、腕、髋、膝和踝的枢轴装配。袖子、裤腿及披风使用[连续蒙皮](../../src/app/templates/assembly.rs)。构建时由 [parts.rs](parts.rs) 从以下 13 张透明原画提取 43 张贴图和封面，另外使用项目已有的 5 张光效及道具贴图。

## 素材与生成提示词

以下原画由内置 imagegen 生成。提示词按模板整理，省略早期草稿的角色称呼。实际采用的区域见 [parts.rs](parts.rs)。

<details>
<summary>立绘物理与表情 · 全身</summary>

[dancer.png](dancer.png)

```text
Use the supplied picture ONLY for the costume, face and colors of the AQUA HAIRED WOMAN on the LEFT. Completely redraw her from scratch as a single beautifully painted full-length original Japanese anime RPG character illustration with exquisite believable proportions. The reference has badly assembled anatomy: discard its body proportions, front view, pose, oversized hands, arms, and stiff leg placement completely. Use a fresh natural three-quarter view with graceful contrapposto and a subtle S-curve from shoulder to hip. Her torso turns toward the viewer's right, face toward us. She is a beautiful adult festival dancer, age 25, queenly, warm, calm, as if noticing a koi spirit. A stylish, harmonious slender 7.3-head fashion-anime figure. Small relaxed shoulders sloping naturally from the neck, graceful ordinary human arms of correct length, small delicate hands no longer than the height of her FACE, five elegant fingers, knees at correct height, long beautiful legs. Heel and toe placed with balletic poise, weight bearing on one leg, the other stepping delicately across it. Both feet and entire hair silhouette in frame. Do NOT draw a doll.
She is wearing an exquisite asymmetrical short high-collar festival dress of navy silk, pearl ivory, gold wave patterns and cinnabar embroidered red koi, fine beaded chains, red bow obi and gold tassels, an airy layered pleated skirt in motion. Short flowing white silk bell sleeves ending at her elbows; the sleeve follows gravity. Deep navy silk tights and elegant gold and red ivory ankle shoes. Glossy soft seafoam green hair with a pair of sculptural long turquoise twin ponytails with navy-tipped locks streaming gracefully OUTWARDS BEHIND her in a gentle breeze, two gold and red floral hair ornaments and a small enamel koi hairclip. Keep clear slivers of transparent negative space separating most of the long locks from the main costume silhouette. Expressive large luminous teal eyes OPEN, soft natural smile, pearl highlights and intricate calligraphic fine ink lines.
One forearm gently lifted on the VIEWER'S RIGHT in an elegant inviting gesture, elbow near her waist, hand near the height of her shoulder or heart, palm open to cradle a tiny light but absolutely EMPTY. Her other arm rests naturally beside the skirt, relaxed fingers. Avoid sprawling outstretched arms. Preserve air and negative space between her raised hand and body. Hands small and delicately rendered. Professional high-end mobile game summon key visual, masterful Japanese anime cel painting, highly detailed subtle ambient occlusion, soft bounced warm light, rich controlled color harmony, refined textile detail, very clean ink lines, meticulously finished face and silhouette. No joint seams. ONE cohesive full-body painting, NOT a parts sheet.
Portrait orientation 2:3, figure fills 94% of the height. Fully transparent alpha PNG including spaces inside the silhouette. No text or watermarks, no scene, base, ground, background, floating fish, pets, water, stars or magical effects, no cast shadows, no second character, no visual elements outside her own silhouette.
```

</details>

<details>
<summary>立绘物理与表情 · 闭眼</summary>

[dancer_blink.png](dancer_blink.png)

```text
Precise in-place animation cel edit of the attached original adult anime character. Output the exact same full 1024 × 1536 portrait PNG with real transparent background and identical framing. Make ONLY one tiny change: she is gently blinking, both eyelids completely shut. Draw two delicate softly curved dark eyelash strokes exactly where her eyes naturally shut, implying calm contentment. Keep eyebrows, eyes' location, skin colour, nose and smile, bangs, all the surrounding hair strands and lighting pixel-aligned. Do not change anything else. Do NOT move the head, tilt, rotate, resize, zoom, crop, shift, change the pose, redraw the clothes or change the proportions. Everything else including all ornaments, hands and feet must stay in exactly the same spot. No glow or text.
```

</details>

<details>
<summary>换装与属性驱动 · 全身</summary>

[mage.png](mage.png)

```text
Use the supplied reference ONLY for the colors, costume, earrings and facial features of the PINK-HAIRED ADULT WOMAN ON THE RIGHT. Make a brand NEW transparent, polished Japanese anime RPG key visual, one extremely elegant fully integrated full-body illustration of this original celestial magician. Discard the awkward body proportions and stiff limbs of the reference and paint an entirely new natural pose, from scratch. COMPLETELY IGNORE the aqua character. Anatomically harmonious tall elegant adult woman, age 27, about 7.4 heads tall, cinnamon-brown skin with golden soft bounced sunlight, luminous golden eyes OPEN, warm confident knowing smile, chin slightly tilted and soft layered wavy coral-pink bob. Dainty gold and pearl earrings. NO crown or hat yet.
Pose: natural graceful three-quarter contrapposto body turning slightly toward the viewer's LEFT, face toward us with a hint of playful authority. Weight on one long leg, one knee softly bent, elegantly poised feet a short distance apart. S-curve, relaxed sloping narrow shoulders, adult arms of correct natural length and graceful SMALL slender anatomically correct hands, not larger than the height of her face. Her arm on the LEFT of the picture is gently lifted in a spellcasting gesture. Elbow close to waist, gloved palm open facing upwards, hand at about chest height in the clear space OUTSIDE of her silhouette on the viewer's left. The palm is empty, leave free transparent space above this hand. Her other gloved hand is resting lightly on her hip with a naturally bent elbow. No sprawling arms.
Exquisite regal high-collar dress in dark saturated violet silk and pearl white, gold constellations embroidery, gold & pearl star jewelry, white puffed shoulder sleeves, fitted dark violet arm sleeves, short ivory bell cuffs and soft ivory gloves, elegant gold-edged layered high-low asymmetrical skirt, opaque dark plum tights with delicate star embroidery, beautifully matching dark purple star-trimmed boots with folded ivory cuffs, golden heels and little gold eight-point star hardware. A beautiful furled flowing asymmetrical indigo cape lined in amethyst, with delicate gold astronomical charts on the fabric and dangling gold tassels, suspended from the back of her shoulders, sweeping far behind her to the RIGHT of the canvas in a beautiful breeze. Exquisite silhouette with a large airy arc. Inner folds, perspective, believable foreshortening, strong volume. Do not make the cape cover her legs.
Paint her as one cohesive masterfully finished high-end Japanese anime interactive VN character illustration, 2:3 portrait orientation. Ultra refined ink and paint with clean line weights, sharp selective highlights, premium sophisticated details. No seams and NO disjoint parts. Top of hair and toes fully visible, small clean margin all around. Fill ~94% of the height, no crops.
One woman only, transparent PNG, real alpha background, no ground, no shadows outside her silhouette, no halo, no floating star, no light effects, NO star chart floating outside the fabric, no words, no design guides, no scenery, no other people.
```

</details>

<details>
<summary>换装与属性驱动 · 闭眼</summary>

[mage_blink.png](mage_blink.png)

```text
Precise in-place animation cel edit of the attached original adult anime character. Output the exact same full 1024 × 1536 portrait PNG with real transparent background and identical framing. Make ONLY one tiny change: she is gently blinking, both eyelids completely shut. Draw two delicate softly curved dark eyelash strokes exactly where her eyes naturally shut, implying calm contentment. Keep eyebrows, eyes' location, skin colour, nose and smile, bangs, all the surrounding hair strands and lighting pixel-aligned. Do not change anything else. Do NOT move the head, tilt, rotate, resize, zoom, crop, shift, change the pose, redraw the clothes or change the proportions. Everything else including all ornaments, hands and feet must stay in exactly the same spot. No glow or text.
```

</details>

<details>
<summary>换装与属性驱动 · 绯红礼装</summary>

[mage_crimson.png](mage_crimson.png)

```text
A precise in-place skin / palette change of the original supplied game character sprite, portrait transparent PNG exactly 1024x1536. Keep ALL shapes, outlines and positions pixel-aligned to the reference, especially the face, hair, hands and feet. Change ONLY the hue of her dark purple and violet clothing and flowing outer cape fabric to rich DEEP VELVET CRIMSON, garnet and burgundy, retaining the gold stars, gold embroidery, luminous ivory sleeves and all fine details. Elegant deep wine-red skirt with cherry and vermilion accents. Dark tights should stay dark with warm burgundy hints, boots dark garnet. Absolutely no other changes. Same pink hair, same brown skin and neckline, gold eyes open. No new accessories or headwear. Do not rotate or move her body or modify shape, expression, posture or camera. Entire original silhouette and frame exactly preserved. No background, text or props, no outer glow. Transparent alpha background.
```

</details>

<details>
<summary>换装与属性驱动 · 金冠和星盘</summary>

[garnet.png](garnet.png)

```text
Use case: precise-object-edit. The reference is our own rigged sprite atlas. Preserve the same wide 1536x1024 framing and layout, same crisp anime line art, same genuine transparent alpha around every shape. Draw an alternate crimson costume for this character. Keep torso, arm sprites and cape PIXEL REGISTERED in exactly the same positions, sizes, shapes, poses, proportions and folds. Recolor their violet/purple fabric parts deep ruby garnet and wine red. Preserve ivory blouse sleeves, white gloves, gold embroidery, gold clasps, neck skin tone. Only replace the two heads at the left: remove both head sprites and instead put TWO separate standalone accessories in their exact free spaces. At upper left, a beautiful small ornate gold royal tiara with five long pointed star peaks and a ruby at center, detailed red enamel, narrow horizontal arc and openwork base, no head, seen from front, isolated. Lower left, one bright beautiful gold openwork circular celestial astrolabe magic seal, airy thin double rings of interlocking fine orbits and eight-pointed stars, no fill between lines, centered symmetrical, entirely visible with margin. Only the two accessories in the left column. No other additions. Absolutely no glow, guides, frame, checkerboard, labels, numbers or text. Clear transparent PNG background.
```

</details>

<details>
<summary>跃起挥斩 · 头部、躯干、腰甲、披风和腿甲</summary>

[frost.png](frost.png)

```text
Use case: illustration-story. Produce one transparent PNG, a production sprite atlas for an original Japanese 2D anime RPG's skeletal puppet. Wide 3:2 canvas. This is a technical CUT APART rigging parts sheet of a fictional adult woman. Premium polished commercial anime game character art, crisp elegant tapered ink contours, confident graphic cel shadows plus luminous satin gradients and hair rim light, couture construction, consistent soft light from upper left, high detail even at small scale. Palette snow porcelain, ink navy, peacock turquoise, muted gold engraved pinstripes, a red tassel. All parts in a matching 3/4 front view facing the viewer's RIGHT. Draw EXACTLY EIGHT free-floating disjoint pieces arranged in a very clean FOUR COLUMNS by TWO ROWS grid. Each piece vertically centered inside its cell, takes 82 percent of the cell height. Big transparent gutters, rows and columns never touch.
TOP ROW left to right:
1. A single isolated finished anime character head, young adult woman with silver bob hair, wind-tossed angular feathered tufts tapering left, layered turquoise underlocks, ornate gold wing ear ornament and one red tassel, sparkling aqua eyes, confident half smile, face turned 30 degrees to viewer RIGHT. Entire head visible, chin ends, NO neck, NO shoulders.
2. Slim upright ARMLESS upper torso cutout from high navy neck collar through waist, fitted porcelain white and blue aerodynamic fantasy knight breastplate over midnight navy corset with gold filigree fasteners, beautiful teal jewel at collar. No head, arms or hips, vertical straight spine.
3. One short flared hip overskirt only, matching indigo pleats and white armored short side panels, ornate decorated gold belt and red cord, wide at hem. No body, no legs.
4. One separated long tapering teal fabric train, hanging VERTICALLY straight down from a small gathered top, straight long folds, fine gilded feather embroidery down to split swallowtail bottom. Only the fabric, narrow tall shape.
BOTTOM ROW left to right, one individual VERTICAL piece per cell, rounded capped ends to allow overlap at each joint:
1. Single upper arm ONLY, small rounded white wing-shaped shoulder pauldron on top with navy fitted bicep sleeve going down to elbow, NO forearm.
2. Single straight slim forearm ONLY, elbow on top, fitted white and gold bracer leading down to a clenched dark navy gloved fist at bottom. Empty fist.
3. Single upper leg from hip down to rounded knee only, slim fitted dark navy legging, elegant gold strap and small white outer thigh plate. No lower leg.
4. Single vertical white high boot from rounded knee guard to ankle, short boot toe pointing to the RIGHT, navy heel and teal piping.
No full bodies anywhere. Do not assemble the character. No text, no numbers, no guides, no decorative framing, no palette swatches, no dividing lines, no opaque background or white outline, no checkerboard, no cast shadows. True transparent alpha between all 8 distinct sprites, no touching, no cropping.
```

</details>

<details>
<summary>跃起挥斩 · 闭眼、发羽、流苏、披风、手套和靴子</summary>

[frost_detail.png](frost_detail.png)

```text
Precise edit to our original game rig parts sheet. Keep 1536x1024 sheet proportions, same eight cell layout, premium crisp anime artwork, viewed from the same side, NO shadows outside shapes. Prepare the following additional isolated animation control parts in exactly eight disjoint cells for the same heroine:
TOP LEFT, absolutely preserve same exact head silhouette hair all details point for point, only close both eyes for a serene blink. Copy placement and proportions, rotation, smile. TOP SECOND instead of torso show one isolated turquoise and gold elegant ornate feather hair extension, long loose head streamer plume on a single golden fastener, vertical and tapering at bottom. TOP THIRD instead of skirt show one separate red silk cord tassel with turquoise gem clasp and small gold beads, long and vertical. TOP RIGHT: exactly the same long vertical train but recolor it rich crimson red and keep the same gold motif.
BOTTOM ROW: only separated limb parts. Far left, now ONLY one single matching clenched empty gloved hand posed to grip an object, just from a short dark round wrist joint at top to closed fist at bottom, dark navy glove with golden knuckle trim. Second column, one single separate vertical forearm bracer as in reference, with the hand entirely removed, ending at the wrist. Third column, one single isolated white ankle boot shoe only, in side view with heel left and toe facing right, ankle and foot only NO leg shaft. Last column right, one separate straight vertical shin guard from knee armor to very bottom of ankle, matching white with gold edges, NO foot or heel at all. All limb sprites have smooth closed ends for pivot overlap. Do not connect any parts. No leg below the shoe, nothing outside the eight subjects. Real transparent background, no labels, words, gridlines or arrows.
```

</details>

<details>
<summary>跃起挥斩 · 上臂、前臂和腿甲</summary>

[joints.png](joints.png)

```text
This is a replacement parts atlas for the TWO original adult anime characters in the attached wardrobe reference. Make a NEW transparent landscape 1536x1024 atlas of EIGHT completely separate 2D paper-doll limb parts. Match their costume colors, line weight, detailed high-end Japanese role playing game cel shading and gold speculars meticulously. Fill a strict FOUR COLUMNS BY TWO ROWS grid. Invisible grid. The centers of the four columns are exactly x = 12.5%, 37.5%, 62.5%, 87.5%. Two rows, first row center y=25%, second row center y=75%. Each item is a straight vertical piece about 41 percent of the canvas height in its own cell. No art in the horizontal gap at mid-height. Exactly EIGHT isolated pieces.
These parts have smoothly rounded CLOSED ends for overlapping joints: never show inside, NO black ellipse, aperture, hole, flat cut or open end on any part. Their axes must go straight down. No hands, no feet and no other body parts. Every piece floating, isolated, fully visible.
TOP ROW all for the silver winged knight in the reference, facing toward the right:
1. ONE complete UPPER ARM from shoulder to ELBOW only. Rounded pearl white articulated pauldron with a turquoise teardrop and layered white wing feathers flaring out LEFT, gold piping, and smooth midnight-blue fitted fabric sleeve extending down to a plain navy smoothly rounded elbow. The circular fabric at elbow is solid. Center the arm vertically beneath the shoulder. No wrist.
2. ONE silver armored FOREARM from elbow to wrist only. A perfectly rounded ornamental elbow plate shaped like an elegant pearly silver leaf at the TOP of the piece, surrounded by fine gold trim and a long sleek, narrow silver vambrace tapered toward the closed wrist with one small turquoise jewel near the wrist. NO black openings, show the OUTSIDE ONLY. No fingers.
3. ONE upper arm of her FAR side from shoulder to elbow only. Same design as the first, but has a far smaller slim white and gold shoulder cup, no wing feathers. Snug midnight blue fabric sleeve extends down to solid round navy elbow. No wrist.
4. ONE FAR-SIDE THIGH from hip to knee only. A graceful, plain dark fitted midnight blue stocking thigh, one thin gold pinstripe down the outer edge. Both ends completely rounded with no seams and no open ends. No large armor, no ornaments.
BOTTOM ROW all for the golden jacket courier man in the reference. Draw a pair of dark charcoal blue-black military-style trouser legs in FOUR PARTS, ALL hanging STRAIGHT DOWN, the medium width upper sections taper at the knee, the lower sections taper to the ankle. Keep proportions elegant, not chunky, for a tall stylish young adult man. Each separate part is around 2.65 to 3 times taller than wide. All four items in this row must be the same height.
1. ONE near THIGH section ONLY dark charcoal blue-black trousers from high hip to knee, matching the reference with one rectangular utility cargo pocket on the left side with a yellow envelope motif and a single leather strap with brass buckle. Cloth folds, solid round cloth knee at bottom.
2. ONE lower pants leg ONLY, dark charcoal blue-black, from ROUND fabric covered knee at TOP to fitted cuff at ankle, subtle cloth folds, fine golden orange side stripe, with one brown leather band just BELOW the knee and a brass buckle, matching the reference. Knee must be a continuous round closed cap of cloth. No shoe.
3. ONE far thigh, dark charcoal blue-black trouser THIGH section ONLY, from upper hip to knee, similar but no cargo pocket and NO straps. Clean rounded solid end at knee.
4. ONE far lower pants leg ONLY, matching dark charcoal blue-black, from round fabric covered knee to ankle, with subtle folds, NO belts, NO straps, NO shoes, slim cuff at bottom.
All items separated by ample even blank space and must never touch. No glow, no shadows outside objects, no outlines around groups, no gradient background, no extra parts. No guide lines, lettering or labels. Transparent PNG with real alpha.
```

</details>

<details>
<summary>双足行走与奔跑 · 头部、躯干和围巾</summary>

[courier.png](courier.png)

```text
A real transparent alpha PNG landscape canvas 3:2. Production cutout animation atlas for an ORIGINAL Japanese anime RPG. EXACTLY EIGHT separate puppet parts, evenly arranged on a rectangular grid of FOUR columns by TWO rows. Clean generous clear gutters, no contact. Center ONE distinct object per cell. All parts from the same fashionable adult male parkour air-mail courier in a front three-quarter pose facing to the RIGHT. Strong graphic anime stylization, exquisitely sharp fine dark ink edges, hard cel shadows, soft occlusion and glints on brass trim, luxurious professionally finished Japanese game illustration, no brush marks, expressive face, urban 1940s pilot meets neo Tokyo techwear. Color story: saffron yellow, burnt orange, carbon black blue, petrol teal with ivory cloud motifs. Coherent upper left light.
TOP ROW from left:
1. ONLY a handsome single adult man's HEAD, 3/4 right-facing, warm tan skin, adventurous smile, sparkling honey eyes, determined eyebrows, windswept unruly ink-teal hair with a few bright turquoise tips swept towards the left, iconic amber aviator goggles pushed up onto hair and a tiny feather charm by ear. No neck or shoulders, end just under chin.
2. UPRIGHT ARMLESS TORSO ONLY. Golden cropped courier jacket with fitted black undershirt, short orange scarf around the neck, diagonal cross body strap and tiny satchel on chest, buttons like envelope clasps, ends at navel. Only shoulder sockets, absolutely NO sleeves, arms, hips or head.
3. ONLY waist and hips: harnessed brown utility belt with a single small mail pouch on charcoal cargo shorts ending immediately below crotch, no thighs, no legs.
4. A single loose burnt orange scarf end, long narrow strip of silk falling VERTICALLY from top to bottom, long satin folds, golden feather emblem and two tapered points at bottom.
BOTTOM ROW only FOUR single straight vertical cutout limb parts, upper end at top, rounded ends for joint overlap. Tall narrow:
1. ONE individual upper arm ONLY: saffron flight jacket puffy yellow sleeve and tiny embroidered wing patch with ribbed dark trim at elbow, from rounded shoulder to elbow.
2. ONE forearm only: slim black technical undersleeve from elbow to a single clenched brown fingerless-gloved fist at the BOTTOM; tiny copper watch. Straight vertical.
3. ONE individual upper leg, dark teal slim cargo pant leg with a strap from hip down to rounded knee, NO boot.
4. ONE individual lower leg, from rounded knee at top to integrated chunky high-top running shoe at bottom pointing RIGHT, technical dark fabric with orange straps and golden yellow sneaker armor. Not a pair!
No humans shown assembled. No full bodies. No additional heads. No other items. No text, no mess, no labels, no numbers, no stickers, no borders, no ground, no shadows falling outside pieces, no checkerboard. Real transparency all around every piece.
```

</details>

<details>
<summary>双足行走与奔跑 · 闭眼、邮包、纸飞机、手套和鞋</summary>

[courier_detail.png](courier_detail.png)

```text
Precise edit. Use the provided original anime courier sprite sheet as a reference for the next set of eight separate animation pieces in the same style, same 4 columns x 2 rows grid and 1536x1024 frame. TOP LEFT: exactly preserve the adult man's head pixel for pixel, same position, goggles, hair, feather, colors and smile but close his eyes like a soft natural blink. All other cells are new parts matching the same character. TOP SECOND: only a little worn brown leather messenger satchel with two small letters sticking out, brass buckles and a small winged mail emblem. Closed, no shoulder strap. TOP THIRD: A single little ivory and orange folded PAPER AIRPLANE with painted gold accent along its wing, aerodynamic paper folds arrow-shaped, horizontal flying towards the RIGHT. TOP FOURTH: a single long ivory feather with sunset orange tip hanging down from a tiny brass clip, vertical.
BOTTOM ROW: all detached matching sportswear pieces following the original character design. 1. ONLY one single brown leather fingerless gloved fist with short cuff at TOP, fingertips tucked into fist at bottom, no arm. 2. ONLY one single isolated straight vertical forearm from dark elbow joint at top through black undersleeve to copper wristwatch at very bottom, NO hand. 3. ONE matching yellow black and tangerine athletic high top sneaker, heel on left, toe on right in side view with a little rounded ankle cuff, NO leg. 4. ONLY the lower leg from rounded knee to ankle vertical black slim techwear pant leg with decorative orange leg strap. NO foot, no shoe. Generous clear gutters, each complete object fully inside its cell with transparent background. Premium cel shaded anime style, elegant graphic contours and highlights. NO other items, text, labels, lines, no badges, fake checkerboards or cast shadows. True transparent alpha PNG.
```

</details>

<details>
<summary>双足行走与奔跑 · 连续衣袖、裤腿和腰部</summary>

[flight.png](flight.png)

```text
A clean atlas of FIVE separate transparent garment pieces for an original professional Japanese anime cutout animation. This is a precise wardrobe completion for ONLY the male adult sky courier in the attached character reference, not the woman. Use the same dark teal & charcoal pants, saffron yellow jacket, envelope motif, leather and gold detailing. The consumer of this PNG is a skeletal animation mesh, so anatomical axis and proportions are crucial. All objects must be straight vertical, seen from side, with softly rounded tops, edges and bottoms and NO visible cut-off surfaces.
Landscape 1536x1024 PNG, with FIVE separate columns of equal width. Centers of columns are x 10%, 30%, 50%, 70%, 90%. Clear generous transparent vertical gap between the columns.
FIRST column: a SINGLE entire long, slim, straight fully connected trouser LEG from rounded upper thigh to fitted ankle. No waist, no hip and no foot. The center of the knee is at the exact vertical middle of the sprite, folds on the knee itself. Side view facing right, in dark charcoal fabric with a dark blue-green tint. A leather strap leading into a rectangular cargo pocket on the upper thigh with a small gold flying envelope insignia. One orange-brown leather band around the shin at y=70%. Beautiful realistic folds across knee. Leave knee free of decoration. A narrow ribbed cuff at the ankle. Use almost the entire height y 4% to 96%. Width to height of this piece must be 1:5.
SECOND column: ONE other full trouser leg of the same length. The far leg. Identical proportions but no strap or cargo pocket, just a plain, elegant slim straight charcoal pants leg with angled cloth folds, cuff at ankle bottom and no shoe. Same lighting and fabric. Roundly closed top.
THIRD column: ONE complete long sleeve from rounded shoulder to the wrist. No hand, no openings or black holes. Same saffron-yellow rolled flight jacket sleeve as the reference with its charming winged envelope patch and leather tab, smoothly transitioning at its midpoint to a supple tight dark charcoal fabric undersleeve, with small black watch with golden trim at wrist. Hangs vertically straight. Full length straight arm, narrow natural proportions. Length to max width ratio 4.25:1. Top to bottom y=4 to 96%. Halfway along its length is the elbow, with soft fabric folds transitioning from yellow to dark at mid-length.
FOURTH column: ONE more hanging complete long sleeve for the other arm, same height same proportions and design, but no watch and no insignia or patch. Bright golden rolled jacket over fitted dark undersleeve hanging down, smooth continuous fabric, wrist at the bottom.
FIFTH column: only ONE short detached hip section of dark charcoal men's trousers at the center of this column. Worn brown leather belt with a large rectangular bronze buckle and small golden letter pouch at the right. The shape of the fabric BELOW the belt must round downward to a curved V like a brief to fit between legs. Short in height, wider than tall. NO LEGS. No torso. No more items.
EXACTLY five items, on a plain transparent alpha canvas. Absolutely NO faces, body, feet, shoes, hands or characters. NO darkness outside silhouettes. NO cast shadows. No lettering, grid lines, annotations, labels or background. High visual clarity and beautifully controlled cel shading, refined detailed, crisp elegant costume illustration.
```

</details>

<details>
<summary>鲤鱼旗、锦鲤和星坠</summary>

[festival.png](festival.png)

```text
Use case: professional hand-painted Japanese anime game cutout sprites. Make a wide 3:2 PNG atlas with four completely separate clean cutout items, jewel-like detailed cel shading and fine calligraphic linework, coordinated themed set from a fantasy lantern festival by the sea. No cast shadows, absolutely transparent between objects.
TOP HALF across the whole width: ONE extremely beautiful wide long HORIZONTAL Japanese festival KOINOBORI koi silk windsock banner. Red, pearl ivory and deep teal blue, with meticulously inked gold-edged scallop fish scales and curling cresting wave motifs, fabric folds, one jewel-dark eye with a gold ring. Straight horizontal long cylindrical cloth tube suspended taut with its open round mouth-ring at extreme LEFT and its elegant forked silk tail streamers at the extreme RIGHT. Exactly four to five times as wide as tall. The banner is a fabric fish, side view, NO supporting pole, NO string. All of it visible in the upper half.
Below that, THREE smaller ornate sprites neatly separated in one horizontal bottom row, plenty of clear gap:
Bottom left, ONE cute polished chibi mascot, a floating miniature round white and scarlet koi spirit familiar with large round eyes, little golden horn crown and two delicate fins, charming and joyful, facing three-quarter right.
Bottom middle, ONE individual graceful red and ivory fancy ornamental koi fish swimming horizontally to the RIGHT in clean side view, long flowing translucent pearly tail streaming to the left, beautiful flowing fins separated from body silhouette, open golden eye, no water or bubbles.
Bottom right, ONE unattached ornate eight-pointed celestial star pendant, elegant outer circle of polished gold around a luminous lavender octahedral diamond, white glints, tiny pearl hanging below.
No other items. Airy gaps, no objects touching, no shadows, no cutoffs. NO checkerboard, no text, no backplate, numbers, labels, border, grids or letters. Genuine transparent alpha background.
```

</details>
