# 官网互动立绘与背景

使用内置图像生成工具制作。网页资源位于 [site/assets/character](../site/assets/character/)，各部件沿用 1254 × 1254 的原稿坐标，裁切位置见 [portrait.js](../site/js/portrait.js)。表情图以原稿面部为参照，眼珠取自惊讶表情。模板封面与动画包另取自编辑器内置案例。

## 生成提示词

### 立绘原稿与颈部 neck.webp

```text
Use case: original premium Japanese anime game character illustration for a professional skeletal animation studio. Create a single stunning, refined, full-color anime sprite on real transparent alpha, with NO background. Square canvas. One beautiful adult woman age 24, the animation atelier's thread artist. WAIST-UP CLOSE PORTRAIT, fills the image, tip of hair to natural waist, torso clipped ONLY by the bottom edge like key visual art. Top of head fully inside canvas with slight margin. Face centered horizontally, fills 26-30% width, both eyes horizontal, lightly smiling sweetly with lips closed, looking DIRECTLY at viewer, face almost perfectly frontal with a subtle hint of turn, shoulders at elegant 3/4 towards screen left. No hands in frame. Graceful and expressive, slim natural adult shoulders and neck. Charming sparkling blue-green tourmaline eyes with detailed crisp iris facets, dark upper lashes, peach blush, tiny light glints, adorable calm self-assured expression. Both eyebrows, eyes and smile fully visible, no hair crossing eyes.
Signature silhouette: luminous long satin silver-white hair with soft ice-blue and lavender shadows and midnight-blue undertones, soft airy parted wispy bangs framing face, with a dynamic high voluminous cascading side ponytail flowing out to the RIGHT of the image, curling in a gorgeous elegant arc, tapered flyaways, dark ultramarine wide flowing silk bow and a couple of bright vermilion silk cords. Integrated custom hair ornament at her right temple (screen right) is a small intricate gold filigree swallow carrying a single thin red thread, with a tiny red tassel. Slender drop earrings. Distinctive classy costume of a modern couturier with subtle East Asian influence: high white silk collar with an asymmetric decorative knot at the throat and vermilion cord, tailored dark rich royal blue and ink navy short bolero jacket with exquisite restrained embroidered swallow and gold thread motif, porcelain-white pleated blouse, small gold fastenings, loose sleeves, tasteful, fully clothed, naturally poised. Calm silver hair contrasts rich deep blue clothing and red thread. No props, no particles, no painted shadow on background, no text. Premium anime gacha key art, exquisite delicate clean colored linework, cel-painterly multi-layer coloring and graceful flowing contours, beautiful directional daylight from upper left, intense color accents, breathtaking close attention to face, well-defined edges. It should read as a lavish hand-illustrated iconic flagship live character at web hero scale, NOT 3D, NOT realism, NOT chibi, NOT a generic robot. Exactly one single continuous upper body cutout with all empty spaces fully transparent.
```

### 头发与面部 head.webp

```text
Use case: precise commercial game sprite separation. Create the matching HEAD-and-hair layer of this supplied original anime character. Keep the entire existing head, face, eyes, eyebrows, smile, hair including large right side ponytail and the narrow white tendril descending down left foreground, bow, ribbon, earrings and hair accessories absolutely identical, locked to the supplied pixel coordinates. Make all of the jacket, collar, silk blouse, red knot on chest, shoulders and costume fully transparent. No neck below the jaw line. Complete any hair behind the shoulders. Keep same charming expression, azure eyes, exact spacing and lighting. No other changes. Do not zoom in, shift, rotate, resize or recenter: keep the original absolutely exact placement of every strand of hair and every facial feature for registration. Transparent alpha cutout for a 2D skeletal rig; big empty transparent area below left is intentional. Full square transparent background, no text, no body.
```

### 衣装 coat.webp

```text
Use case: production sprite layering. Draw JUST the clothed torso layer from our supplied animation character on real alpha transparency. Extract the costume including the white silk collar, sleeve shoulders, blue jacket and red ribbons with PERFECT registration to the supplied image. Hide the head, earrings, ALL hair including long side ponytail and the foreground curl, all facial and hair accessories, and reveal the otherwise hidden parts of the costume and neckline. The thin white hair lock ON TOP of the left shoulder must be removed and the gold embroidery continuous below. Leave a short natural smooth neck at the top of the collar, rounded and softly shaded above for underlap of the separate chin layer. No head or hair whatsoever. Do not add anything. A transparent costume layer for Live2D production. EXACT same coordinates, scale and orientation. Keep all transparent area above, even though that leaves the top 42% of the square fully empty. Keep the bottom clipping and image size identical. No mannequin, no person, no text, no background, no extra objects.
```

### 笑脸 smile.webp

```text
Use case: precise 2D anime facial animation cel edit. Treat the attached original silver-haired woman's portrait as a locked pixel-aligned animation cel. Change ONLY her two eyes and her mouth into a delighted sweet laughing smile. Both eyelids completely shut, beautifully detailed dark eyelashes curved in little happy upward arches (eye-smile), keep eyebrows and entire hair ABSOLUTELY UNCHANGED, raise the corners of her mouth into a small open-mouth delighted smile with a tiny strip of white upper teeth above a pink tongue, faint warmth to the blush. Exact same illustration quality. Eyes must stay on their original axis and spacing. Preserve the precise current placement of the face, hair, ears, nose, neck and outfit, pose and scale EXACTLY. DO NOT zoom crop rotate or change the angle, size, lighting or colors. Same full square transparent canvas and fully transparent background. No text or effects. This is the matching smiling expression layer of a sprite and must line up precisely.
```

### 闭眼 blink.webp

```text
Use case: precise anime facial animation cel edit. Treat the attached original silver-haired woman's portrait as a locked pixel-aligned animation cel. Change ONLY her two eyes into the naturally CLOSED neutral resting phase of a normal blink. Calm softly closed eyes. Beautiful delicate dark upper lash lines which arch DOWNWARD in a shallow U, descending to rest on the lower eyelids, as though she is peacefully dreaming. No irises visible at all. NOT smiling crescent arches. Keep her mouth, eyebrows, blush and the entire surrounding hair unchanged. Preserve the precise current placement of the face, eyeliner corners, eyes, hair, ears, nose, neck, accessories, outfit, pose, scale and shapes EXACTLY. DO NOT zoom crop rotate or change the angle, size, colors or lighting. Same full square transparent canvas and fully transparent background. No text or effects. This is the matching closed eyelids layer of a sprite and must line up precisely.
```

### 惊讶 surprise.webp

```text
Use case: precise anime facial animation cel edit. Treat this original silver-haired woman's portrait as a fixed transparent animation cel. Make an adorable surprised expression for her in an interactive visual novel. Edit ONLY her eyes, mouth and eyebrows. Her two teal eyes are wide open rounder (upper lids have risen slightly), beautiful bright glossy animated irises with sparkles, eyebrows raised just a little, her mouth now a small parted pink o shape with no teeth, sweetly surprised and a little flustered, rosy cheeks. Mouth stays at the center of the old lips. Absolutely lock the outlines, colours, hair and face position, spacing of eyes, outfit and everything else. Do not zoom or crop or recompose. Same exact angle dimensions, style, pose and identical framing, full square transparent background. No added symbols, no text.
```

### 背景 sky.webp

```text
Use case: background art only for a high-end hand-drawn East Asian anime animation software website. An ultra-wide cinematic 2.5:1 panoramic painted SKY SCENE with a luscious but sophisticated blue, glacial aqua, white cloud and periwinkle palette with light paper watercolor texture. It is morning, looking out over a distant lake with pale hazy traditional water town tiled blue Chinese roofs and a subtle elegant pagoda silhouette at the FAR RIGHT edge. Emphasis sky and pure space. Light-filled, graceful and breezy. Thin painterly cirrus streaks and sculptural sunlit anime cumulus rising at the bottom right. A small pair of dark blue swallows mid-flight in the distant upper right. Just a few fine gold drifting gingko leaves catching sunlight. Exceptionally polished cinematic Japanese animation background painting. A quiet luminous world. Important layout: LEFT 48 PERCENT entirely empty nearly white sky with very pale cloud haze for text overlay, no subjects or details there. Upper right half vivid luminous rich sky blue, where a silver-haired character will be placed later separately, so no bright white in the center-right. At the very right corner a delicate bough with slightly out-of-focus blue leaves and small white blossoms drifting in from the top. Only the bottom 15% should have a far horizon. No human beings, NO characters, NO floating islands, NO modern buildings, NO text or graphics, NO logos, NO typography, NO border, no lens flares, no white sparkles, no purple gradient, no interface. Just the painted wide sky landscape panorama, landscape orientation.
```
