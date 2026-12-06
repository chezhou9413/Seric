Shader "Seric/2D Fill"
{
    Properties
    {
        _MainTex ("贴图", 2D) = "white" {}
        _DarkColor ("暗部染色", Color) = (0,0,0,1)
        _FillColor ("填充色", Color) = (1,1,1,1)
        _FillAmount ("填充强度", Range(0,1)) = 0.6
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
            #pragma fragment FillFragment
            #include "Seric2D.cginc"
            fixed4 _FillColor;
            half _FillAmount;

            //保留透明边缘和顶点透明度，仅替换可见像素的颜色。
            fixed4 FillFragment(SericVaryings i) : SV_Target
            {
                fixed4 c = SericColor(i);
                c.rgb = lerp(c.rgb, _FillColor.rgb * c.a, _FillAmount * _FillColor.a);
                return c;
            }
            ENDCG
        }
    }
}
