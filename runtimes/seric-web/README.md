# Seric Web 运行时 0.0.2

把 Seric 编辑器导出的 `.srb` 或 `.seric` 放到静态站点，保留骨架中记录的图集文件和相对路径。网页使用 WebAssembly 求解骨架、WebGL 2 绘制网格。需要把整个角色嵌入一个文件时，在编辑器选择「单文件 HTML」即可离线打开。

## 在网页中播放

用 `npm install ./seric-web-runtime-0.0.2.tgz` 安装本地包。将丝线导出的“引擎角色包”目录原样放到站点。使用构建工具时，从 `@seric/web-runtime` 导入。下面的原生 ES 模块示例使用放在站点 `/seric/` 的包目录。

```html
<canvas id="actor" width="640" height="480"></canvas>
<script type="module">
  import { loadSericPlayer } from '/seric/src/index.js';
  const canvas = document.querySelector('#actor');
  const actor = await loadSericPlayer('/characters/Demo/Demo.srb');
  actor.playAnimation('待机呼吸');
  actor.bindSlotPicking(canvas, (name, hits) => {
    canvas.title = name ? name + '（此处 ' + hits.length + ' 层）' : '';
  });
  let last = performance.now();
  let request;
  function draw(now) {
    actor.update((now - last) / 1000);
    last = now;
    actor.render(canvas, canvas.width / 2, canvas.height / 2, 1);
    request = requestAnimationFrame(draw);
  }
  request = requestAnimationFrame(draw);
  window.addEventListener('pagehide', () => {
    cancelAnimationFrame(request);
    actor.dispose();
  }, { once: true });
</script>
```

`actor.setSkinNames(names)` 按导出名称叠加皮肤，数组靠后者优先覆盖。`actor.getBoneTransform(name)` 返回角色坐标中的 `{a,b,c,d,x,y}`，二维点变换为 `(a*u+b*v+x, c*u+d*v+y)`。插槽用 `actor.findSlot(name)` 查询，返回 -1 表示名称不存在。通过 `actor.skeleton` 可以列出当前角色提供的所有名称。

`loadSericPlayer` 根据骨架内的纹理 ID 加载图集。对于 `hero.sericproj/runtime/skeleton.srb` 和同级项目目录下的 `assets/`，传入 `{ textureBase: '../' }`。骨架、WASM 或图集读取失败时，返回的 Promise 会报告错误。静态文件通过 HTTP(S) 提供，跨域图片需允许来源站点访问。

## 游戏代码

- 已经取得字节时，用 `await SericWebPlayer.create(bytes, wasm)`。`wasm` 可传 URL、字节或预编译的 `WebAssembly.Module`。用 `setTextureImage(id, image)` 绑定已加载的图集。
- `setTrack(track, animation, loop, alpha, mixSeconds)` 支持多轨混合。`setSkins([0, 2])` 叠加皮肤。`update(dt)` 后调用 `events()`，可取得这一帧触发的事件名。
- `frame()` 返回当前顶点、索引和绘制批次。`commandDarkColor(index)` 读取批次暗部色。`getPointWorld(slot)` 和 `hitTestBoundingBox(slot, x, y)` 可用于跟随挂点、响应命中。几何数组为运行时内存视图，需要跨帧保存时请复制。

## 点选、换装和挂接

单击画布会保留最前部件的原色并淡化其余图块。按住 Alt 再单击可逐层查看，点空白恢复。回调收到选中名和该点全部插槽，触屏界面可以直接把列表做成选择菜单。暂停绘制循环时，在回调里按当前视图参数再调用一次 `render`。解绑用 `bindSlotPicking` 的返回函数，销毁播放器也会解绑。

| 调用 | 结果 |
| --- | --- |
| `playAnimation(name, loop, mixSeconds, track, alpha)` | 找到动作返回 true。在轨道 0 播主动作，在轨道 1 或更高层混合其他动作。 |
| `clearTrack(track)`、`evaluate(seconds)` | 前者移除该轨，后者定位主轨并重置其过渡和物理状态。暂停时可以继续选图。 |
| `setSkinNames(names)` | 按数组顺序应用整套皮肤。空数组恢复默认附件，名称缺失返回 false 并保留原装扮。 |
| `getBoneTransform(name)`、`getSlotTransform(name)` | 返回角色局部二维仿射矩阵，找不到返回 null。插槽挂件跟随所属骨骼。 |
| `pickSlots(x,y)`、`pickAtClient(canvas,clientX,clientY)` | 前者接收角色坐标，Y 向上。后者接收浏览器事件坐标，并沿用该画布最近一次渲染的缩放与原点。结果从前向后，未命中返回空数组。 |
| `highlightSlot(name)`、`highlightedSlot` | 可按返回列表直接选后方图层。传 null 清除；名称无效返回 false。 |
| `setPhysics(enabled,wind,gravity)`、`resetPhysics()` | 改变角色的风力偏移和重力倍数。传送后可清除惯性。 |
| `events()`、`getPointWorld(i)`、`getBoundingBoxWorld(i)` | 在 update 后读取该步事件、Point 附件的位置和角度、BoundingBox 的顶点。坐标均在角色空间。 |

```js
actor.playAnimation('跃起挥斩', false, 0.15);
const skins = actor.skeleton.skins.map(s => s.name);
if (skins.length) actor.setSkinNames(skins.slice(0, 2));
const mount = actor.getSlotTransform('剑柄');
//原点和缩放与本帧 render 的参数一致，DOM 标记可使用相应的 CSS 像素换算。
if (mount) drawEquipmentAt(originX + mount.x * zoom, originY - mount.y * zoom);
```

这里的 `drawEquipmentAt` 是游戏自己的绘制函数。内置演示提供“待机呼吸”“跃起挥斩”和“流光旋舞”三个动作。可点透明区域由引擎角色包导出的图集遮罩决定。早期裸 SRB 和普通 JSON 可以按三角形命中，重新导出角色包可获得像素覆盖。
