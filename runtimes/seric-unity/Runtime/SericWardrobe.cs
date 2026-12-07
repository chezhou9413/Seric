using System;
using System.Collections.Generic;
using Newtonsoft.Json.Linq;
using UnityEngine;

namespace Seric.Unity
{
    //把一张完整 Sprite 对应到现有蒙皮附件；可指定模板在原图集中的 UV 区域。
    [Serializable]
    public sealed class SericSpritePart
    {
        public string slot, attachment;
        public Sprite sprite;
        public Rect? sourceUv;
    }

    //每项描述紧随其后的直通 RGBA8 图像，行从上到下排列。
    public struct SericAtlasPart
    {
        public string slot, attachment;
        public int width, height;
        public Rect? sourceUv;
    }

    //运行时纹理绑定只影响当前角色实例。
    public partial class SericSkeletonRenderer
    {
        private readonly Dictionary<uint, Texture2D> _runtimePages = new Dictionary<uint, Texture2D>();
        private readonly HashSet<uint> _ownedPages = new HashSet<uint>();

        //外部纹理的生命周期由传入方管理。传空解除该页。
        public void BindRuntimePage(uint id, Texture2D texture)
        {
            if (id == 0) throw new ArgumentOutOfRangeException(nameof(id));
            if (_runtimePages.TryGetValue(id, out var old) && old == texture) return;
            if (_ownedPages.Remove(id)) ReleaseObject(old);
            if (texture) _runtimePages[id] = texture;
            else _runtimePages.Remove(id);
        }

        //重新映射原附件的纹理坐标，保留原有蒙皮和变形。UV 坐标从左上角计。
        public void RemapAttachment(string slot, string attachment, uint? page, Rect? uv = null, Rect? sourceUv = null) =>
            ApplyCommand(new JObject { ["op"]="remap", ["slot"]=slot, ["attachment"]=attachment,
                ["page"]=page, ["uv"]=RectJson(uv), ["sourceUv"]=RectJson(sourceUv) });

        //按当前实例的附件顺序生成图集并写入纹理。
        public Texture2D PackAtlas(uint page, SericAtlasPart[] parts, byte[] rgba, int maxSize = 2048, int padding = 1)
        {
            var regions = new JArray();
            foreach (var part in parts)
                regions.Add(new JObject { ["slot"]=part.slot, ["attachment"]=part.attachment,
                    ["width"]=part.width, ["height"]=part.height, ["sourceUv"]=RectJson(part.sourceUv) });
            var atlas = Command(new JObject { ["op"]="packAtlas", ["page"]=page, ["parts"]=regions,
                ["maxSize"]=Math.Min(maxSize, SystemInfo.maxTextureSize), ["padding"]=padding }, rgba, out var pixels);
            int w = (int)atlas["width"], h = (int)atlas["height"];
            FlipRows(pixels, w, h);
            var texture = new Texture2D(w, h, TextureFormat.RGBA32, false) {
                name = "Seric Atlas " + page, wrapMode = TextureWrapMode.Clamp, filterMode = FilterMode.Bilinear
            };
            texture.LoadRawTextureData(pixels);
            texture.Apply(false, true);
            BindRuntimePage(page, texture);
            _ownedPages.Add(page);
            SubmitPose();
            return texture;
        }

        //按精灵自身几何和 UV 取图，支持图集旋转、裁边和关闭 Read/Write 的原图。
        public Texture2D PackSprites(uint page, SericSpritePart[] parts, int maxSize = 2048, int padding = 1)
        {
            var entries = new SericAtlasPart[parts.Length];
            var images = new byte[parts.Length][];
            int length = 0;
            for (int i = 0; i < parts.Length; ++i)
            {
                var part = parts[i];
                if (part == null || !part.sprite) throw new ArgumentException("换装部件缺少精灵");
                var size = part.sprite.rect.size;
                entries[i] = new SericAtlasPart { slot = part.slot, attachment = part.attachment,
                    width = Mathf.RoundToInt(size.x), height = Mathf.RoundToInt(size.y), sourceUv = part.sourceUv };
                images[i] = SericSpritePixels.Read(part.sprite, entries[i].width, entries[i].height);
                length = checked(length + images[i].Length);
            }
            var rgba = new byte[length];
            int offset = 0;
            foreach (var image in images) { Buffer.BlockCopy(image, 0, rgba, offset, image.Length); offset += image.Length; }
            return PackAtlas(page, entries, rgba, maxSize, padding);
        }

        //表示原图中的两角，支持翻转坐标。
        private static JArray RectJson(Rect? value) =>
            value is Rect r ? new JArray(r.x, r.y, r.x + r.width, r.y + r.height) : null;

        //在 Unity 的自下而上纹理与原生的自上而下纹理间转换。
        internal static void FlipRows(byte[] rgba, int width, int height)
        {
            int stride = width * 4;
            var row = new byte[stride];
            for (int y = 0; y < height / 2; ++y)
            {
                int top = y * stride, bottom = (height - 1 - y) * stride;
                Buffer.BlockCopy(rgba, top, row, 0, stride);
                Buffer.BlockCopy(rgba, bottom, rgba, top, stride);
                Buffer.BlockCopy(row, 0, rgba, bottom, stride);
            }
        }

        //一起回收当前实例创建的图集。
        private void ReleaseRuntimePages()
        {
            foreach (uint id in _ownedPages) ReleaseObject(_runtimePages[id]);
            _ownedPages.Clear();
            _runtimePages.Clear();
        }

        //临时材质、网格和纹理在编辑模式立即释放。
        internal static void ReleaseObject(UnityEngine.Object value)
        {
            if (Application.isPlaying) Destroy(value);
            else DestroyImmediate(value);
        }
    }
}
