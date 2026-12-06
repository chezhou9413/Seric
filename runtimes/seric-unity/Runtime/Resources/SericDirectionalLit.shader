Shader "Seric/2D Directional Lit"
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
            Tags { "LightMode"="ForwardBase" }
            CGPROGRAM
            #pragma vertex LitVertex
            #pragma fragment LitFragment
            #pragma multi_compile_fwdbase
            #include "Seric2D.cginc"
            #include "Lighting.cginc"

            //平面骨架以朝向相机的一面接收主方向光和环境光。
            SericVaryings LitVertex(SericVertex v)
            {
                SericVaryings o = SericVert(v);
                half3 n = UnityObjectToWorldNormal(float3(0,0,-1));
                o.light = max(0, ShadeSH9(half4(n,1)));
                if (_WorldSpaceLightPos0.w == 0)
                    o.light += _LightColor0.rgb * saturate(dot(n, _WorldSpaceLightPos0.xyz));
                return o;
            }

            //将光照应用于双色着色结果，保留原混合模式的透明度。
            half4 LitFragment(SericVaryings i) : SV_Target
            {
                half4 c = SericColor(i);
                return half4(c.rgb * i.light, c.a);
            }
            ENDCG
        }
    }
}
