import { _decorator, Camera, Canvas, Component, EventTouch, Input, input } from 'cc';
import { SericSkeleton } from './SericSkeleton';

const { ccclass, property } = _decorator;

//放在 Canvas 上，统一处理点击和触摸，可供多个角色共用。
@ccclass('SericSlotPicker')
export class SericSlotPicker extends Component {
  @property(Camera) camera: Camera | null = null;
  @property({type: [SericSkeleton], tooltip: '把显示在最前面的角色放在第一项'}) targets: SericSkeleton[] = [];
  private selected: SericSkeleton | null = null;
  private overlap: string[] = [];

  //使用当前 Canvas 的相机，兼容显式指定的世界相机。
  onEnable() {
    input.on(Input.EventType.TOUCH_END, this.pick, this);
  }

  //离开页面时解绑事件并恢复原色。
  onDisable() {
    input.off(Input.EventType.TOUCH_END, this.pick, this);
    this.clearSelection();
  }

  //拖动手势保留给游戏，轻点时从最前角色开始逐像素查找。
  private pick(event: EventTouch) {
    const point = event.getLocation(), start = event.getStartLocation();
    if (Math.hypot(point.x-start.x, point.y-start.y) > 6) return;
    const camera = this.camera ?? this.getComponent(Canvas)?.cameraComponent;
    if (!camera) throw new Error('SericSlotPicker 需要 Canvas 或指定绘制角色的相机');
    for (const actor of this.targets) {
      if (!actor?.isValid || !actor.enabledInHierarchy) continue;
      const hits = actor.pickAtScreen(camera, point.x, point.y);
      if (!hits.length) continue;
      if (this.selected !== actor) this.clearSelection();
      this.selected = actor;
      this.overlap = hits;
      actor.highlightSlot(hits[0]);
      return;
    }
    this.clearSelection();
  }

  //可直接绑定按钮，循环选择同一点后方的图层。
  selectNextOverlap() {
    if (!this.selected?.isValid || !this.overlap.length) return;
    const i = this.overlap.indexOf(this.selected.highlightedSlot ?? '');
    this.selected.highlightSlot(this.overlap[(i+1) % this.overlap.length]);
  }

  //清除当前控制器所选的角色部件。
  clearSelection() {
    if (this.selected?.isValid) this.selected.highlightSlot(null);
    this.selected = null;
    this.overlap = [];
  }
}
