using UnityEngine;
using UnityEngine.Playables;
using UnityEngine.Timeline;

namespace Seric.Unity
{
    //Timeline 片段按本地秒数定位目标动作。
    public sealed class SericAnimationClip : PlayableAsset, ITimelineClipAsset
    {
        public string animationName;
        public bool looping;
        public ClipCaps clipCaps => ClipCaps.ClipIn | ClipCaps.SpeedMultiplier | ClipCaps.Blending;
        //每个输入保留其独立的片段配置。
        public override Playable CreatePlayable(PlayableGraph graph, GameObject owner)
        {
            var playable = ScriptPlayable<SericClipBehaviour>.Create(graph);
            playable.GetBehaviour().clip = this;
            return playable;
        }
    }

    //传递 Timeline 已计算好的局部时钟与动作绑定。
    public sealed class SericClipBehaviour : PlayableBehaviour
    {
        internal SericAnimationClip clip;
    }
}
