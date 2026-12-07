using UnityEngine;

namespace Seric.Unity
{
    //推进游戏时钟与动作轨道，禁用此组件即可由游戏自行采样渲染器。
    [DisallowMultipleComponent, AddComponentMenu("Seric/Seric Animation")]
    public sealed class SericAnimation : MonoBehaviour
    {
        public string initialSkin;
        private SericSkeletonRenderer rig;
        public SericSkeletonRenderer Renderer => rig ? rig : (rig = GetComponent<SericSkeletonRenderer>());

        //按动作原名进入指定轨道，可由按钮或游戏状态机调用。
        public bool Play(string clip, bool loop = true, float mix = .2f, uint track = 0, float alpha = 1f) =>
            Renderer && Renderer.PlayAnimation(clip, loop, mix, track, alpha);

        //清除叠加轨，其他轨道继续播放。
        public void ClearTrack(uint track) { if (Renderer) Renderer.ClearTrack(track); }

        //恢复自动播放时从当前位置采样，跳过停用期间的移动。
        private void OnEnable() { if (Renderer) Renderer.RebasePhysicsPosition(); }

        //唯一的自动时钟，每帧求解一次并通知网格和挂点。
        private void Update() { if (Renderer) Renderer.Advance(Time.deltaTime); }
    }
}
