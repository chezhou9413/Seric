using UnityEngine;

namespace Seric.Unity
{
    //挂在 Animator Controller 的状态上，让过渡、触发器和图层驱动 Seric 轨道。
    public sealed class SericAnimatorState : StateMachineBehaviour
    {
        public string animationName;
        public bool looping = true;
        [Min(0)] public float mixSeconds = .15f;
        private SericSkeletonRenderer rig;
        private ulong entry;
        private float duration, lastSpeed, lastAlpha;

        //以当前状态的归一化时间起播，状态所在层对应同号的 Seric 轨道。
        public override void OnStateEnter(Animator animator, AnimatorStateInfo state, int layer)
        {
            rig = animator.GetComponent<SericSkeletonRenderer>();
            entry = 0;
            if (!rig || !rig.IsInitialized) return;
            int index = rig.Info.FindAnimation(animationName);
            if (index < 0) { Debug.LogError("Seric 找不到 Animator 状态绑定的动作 " + animationName, animator); return; }
            duration = rig.Info.animations[index].duration;
            lastAlpha = layer == 0 ? 1 : animator.GetLayerWeight(layer);
            rig.PlayAnimation(index, looping, mixSeconds, (uint)layer, lastAlpha);
            entry = rig.GetTrack((uint)layer).entry;
            lastSpeed = Speed(animator, state);
            float time = Phase(state.normalizedTime);
            rig.SetTrackOptions((uint)layer, speed: Mathf.Max(0, lastSpeed), time: time > 0 ? time : (float?)null);
        }

        //常规正向播放走原生时钟和标记事件，反向状态按 Animator 的时间采样。
        public override void OnStateUpdate(Animator animator, AnimatorStateInfo state, int layer)
        {
            if (!rig || !rig.IsInitialized || entry == 0) return;
            float speed = Speed(animator, state);
            float alpha = layer == 0 ? 1 : animator.GetLayerWeight(layer);
            if (speed >= 0 && speed == lastSpeed && alpha == lastAlpha) return;
            if (rig.GetTrack((uint)layer)?.entry != entry) return;
            rig.SetTrackOptions((uint)layer, speed: Mathf.Max(0, speed), alpha: alpha,
                time: speed < 0 ? Phase(state.normalizedTime) : (float?)null);
            lastSpeed = speed;
            lastAlpha = alpha;
        }

        //离开没有后继 Seric 状态的图层时只清理自己创建的条目。
        public override void OnStateExit(Animator animator, AnimatorStateInfo state, int layer)
        {
            if (!rig || !rig.IsInitialized || entry == 0) return;
            if (animator.GetCurrentAnimatorStateInfo(layer).fullPathHash == state.fullPathHash &&
                animator.GetNextAnimatorStateInfo(layer).fullPathHash == state.fullPathHash) return;
            if (rig.GetTrack((uint)layer)?.entry == entry) rig.ClearTrack((uint)layer);
        }

        //折算状态 Motion 的长度与 Animator 的播放速率。
        private float Speed(Animator animator, AnimatorStateInfo state) =>
            state.length > 0 ? duration / state.length * state.speed * state.speedMultiplier * animator.speed : 0;

        //循环状态保留当前圈内相位，单次状态停在尾帧。
        private float Phase(float normalized) =>
            (looping ? Mathf.Repeat(normalized, 1) : Mathf.Clamp01(normalized)) * duration;
    }
}
