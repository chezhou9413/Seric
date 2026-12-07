using UnityEngine;
using UnityEngine.Playables;

namespace Seric.Unity
{
    //将 Timeline 的权重折算为 Seric 从下到上叠加时的轨道权重。
    public sealed class SericTimelineMixer : PlayableBehaviour
    {
        private uint first;
        private bool[] active;
        private SericSkeletonRenderer rig;

        //只按本条 Timeline 的输入数量分配状态。
        internal void Initialize(uint track, int count) { first = track; active = new bool[count]; }

        //播放和手动拖动都使用 Playable 给出的本地时间。
        public override void ProcessFrame(Playable playable, FrameData frame, object playerData)
        {
            var target = playerData as SericSkeletonRenderer;
            if (target != rig)
            {
                Release();
                rig = target;
#if UNITY_EDITOR
                if (rig && !Application.isPlaying) rig.BeginTimelinePreview();
#endif
            }
            if (!rig || !rig.IsInitialized) return;
            float remaining = 1;
            for (int i = active.Length - 1; i >= 0; --i)
            {
                uint track = first + (uint)i;
                float weight = Mathf.Clamp(playable.GetInputWeight(i) * frame.effectiveWeight, 0, remaining);
                var input = (ScriptPlayable<SericClipBehaviour>)playable.GetInput(i);
                var clip = input.GetBehaviour().clip;
                int index = weight > 0 && clip ? rig.Info.FindAnimation(clip.animationName) : -1;
                if (index < 0)
                {
                    if (active[i]) rig.SampleTrack(track, -1, 0);
                    active[i] = false;
                    continue;
                }
                float duration = rig.Info.animations[index].duration;
                float local = (float)input.GetTime();
                float seconds = clip.looping && duration > 0 ? Mathf.Repeat(local, duration) : Mathf.Clamp(local, 0, duration);
                rig.SampleTrack(track, index, seconds, weight / remaining);
                remaining -= weight;
                active[i] = true;
            }
        }

        //销毁播放图或更换绑定时，与游戏轨道分开清理。
        public override void OnPlayableDestroy(Playable playable) => Release();

        //移除本混合器占用的轨道并交还编辑器预览。
        private void Release()
        {
            if (rig)
            {
                for (int i = 0; i < active.Length; ++i)
                    if (active[i] && rig.IsInitialized) rig.SampleTrack(first + (uint)i, -1, 0);
                System.Array.Clear(active, 0, active.Length);
#if UNITY_EDITOR
                if (!Application.isPlaying) rig.EndTimelinePreview();
#endif
            }
            rig = null;
        }
    }
}
