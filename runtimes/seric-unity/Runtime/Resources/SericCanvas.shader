Shader "Seric/Canvas"
{
    Properties
    {
        [PerRendererData] _MainTex ("图集", 2D) = "white" {}
        _SrcBlend ("源混合", Float) = 1
        _DstBlend ("目标混合", Float) = 10
        _SrcAlpha ("源透明度", Float) = 1
        _DstAlpha ("目标透明度", Float) = 10
        _StencilComp ("模板比较", Float) = 8
        _Stencil ("模板值", Float) = 0
        _StencilOp ("模板操作", Float) = 0
        _StencilWriteMask ("模板写掩码", Float) = 255
        _StencilReadMask ("模板读掩码", Float) = 255
        _ColorMask ("颜色掩码", Float) = 15
        [Toggle(UNITY_UI_ALPHACLIP)] _UseUIAlphaClip ("透明裁剪", Float) = 0
    }
    SubShader
    {
        Tags { "Queue"="Transparent" "RenderType"="Transparent" "IgnoreProjector"="True" }
        Stencil { Ref [_Stencil] Comp [_StencilComp] Pass [_StencilOp] ReadMask [_StencilReadMask] WriteMask [_StencilWriteMask] }
        Cull Off ZWrite Off ZTest [unity_GUIZTestMode] ColorMask [_ColorMask]
        Blend [_SrcBlend] [_DstBlend], [_SrcAlpha] [_DstAlpha]
        Pass
        {
            CGPROGRAM
            #pragma vertex Vertex
            #pragma fragment Fragment
            #pragma multi_compile_local _ UNITY_UI_CLIP_RECT
            #pragma multi_compile_local _ UNITY_UI_ALPHACLIP
            #include "UnityCG.cginc"
            #include "UnityUI.cginc"
            sampler2D _MainTex;
            float4 _ClipRect;
            struct VertexData { float4 pos:POSITION; float2 uv:TEXCOORD0; half3 dark:TEXCOORD1; half4 tint:COLOR; };
            struct PixelData { float4 pos:SV_POSITION; float2 uv:TEXCOORD0; half3 dark:TEXCOORD1; float2 local:TEXCOORD2; half4 tint:COLOR; };
            //保留矩形遮罩需要的 Canvas 坐标。
            PixelData Vertex(VertexData v)
            {
                PixelData o;
                o.pos = UnityObjectToClipPos(v.pos);
                o.uv = v.uv; o.local = v.pos.xy; o.dark = v.dark; o.tint = v.tint;
                return o;
            }
            //先计算 UI 裁剪和透明度，最后转换为预乘色。
            half4 Fragment(PixelData i) : SV_Target
            {
                half4 t = tex2D(_MainTex, i.uv);
                half a = t.a * i.tint.a;
                #ifdef UNITY_UI_CLIP_RECT
                a *= UnityGet2DClipping(i.local, _ClipRect);
                #endif
                #ifdef UNITY_UI_ALPHACLIP
                clip(a - 0.001h);
                #endif
                return half4((t.rgb * i.tint.rgb + (1 - t.rgb) * i.dark) * a, a);
            }
            ENDCG
        }
    }
}
