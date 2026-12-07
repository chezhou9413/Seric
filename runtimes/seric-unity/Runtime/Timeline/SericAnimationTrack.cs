using UnityEngine;
using UnityEngine.Playables;
using UnityEngine.Timeline;

namespace Seric.Unity
{
    //绑定 Seric 角色后即可在 Timeline 拖动、切片和交叉淡入。
    [TrackBindingType(typeof(SericSkeletonRenderer)), TrackClipType(typeof(SericAnimationClip))]
    [TrackColor(.22f, .64f, .66f)]
    public sealed class SericAnimationTrack : TrackAsset
    {
        [Min(1), Tooltip("每个片段占用一个连续轨道，同一角色的多条 Timeline 轨请使用不同区间。")]
        public int firstTrack = 16;

        //片段淡入、淡出时保留下层角色动画。
        public override Playable CreateTrackMixer(PlayableGraph graph, GameObject go, int inputCount)
        {
            var mixer = ScriptPlayable<SericTimelineMixer>.Create(graph, inputCount);
            mixer.GetBehaviour().Initialize((uint)Mathf.Max(1, firstTrack), inputCount);
            return mixer;
        }
    }
}
