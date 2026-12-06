Shader "Seric/2DDefault"
{
    Properties
    {
        _MainTex ("贴图", 2D) = "white" {}
        _DarkColor ("暗部染色", Color) = (0,0,0,1)
        [Enum(UnityEngine.Rendering.BlendMode)] _SrcBlend ("Src Blend", Float) = 1
        [Enum(UnityEngine.Rendering.BlendMode)] _DstBlend ("Dst Blend", Float) = 10
        [Enum(UnityEngine.Rendering.BlendMode)] _SrcAlpha ("Src Alpha", Float) = 1
        [Enum(UnityEngine.Rendering.BlendMode)] _DstAlpha ("Dst Alpha", Float) = 10
    }
    SubShader
    {
        Tags { "Queue"="Transparent" "RenderType"="Transparent" "IgnoreProjector"="True" }
        Cull Off
        ZWrite Off
        Blend [_SrcBlend] [_DstBlend], [_SrcAlpha] [_DstAlpha]
        Pass
        {
            CGPROGRAM
            #pragma vertex SericVert
            #pragma fragment UnlitFragment
            #include "Seric2D.cginc"
            //直接输出无光照的双色结果。
            fixed4 UnlitFragment(SericVaryings i) : SV_Target { return SericColor(i); }
            ENDCG
        }
    }
}
