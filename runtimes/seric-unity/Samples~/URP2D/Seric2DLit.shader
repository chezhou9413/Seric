Shader "Seric/URP 2D Lit"
{
    Properties
    {
        _MainTex ("图集", 2D) = "white" {}
        _DarkColor ("暗部染色", Color) = (0,0,0,1)
        _MaskTex ("灯光遮罩", 2D) = "white" {}
        [Normal] _NormalMap ("法线", 2D) = "bump" {}
        _SrcBlend ("源混合", Float) = 1
        _DstBlend ("目标混合", Float) = 10
        _SrcAlpha ("源透明度", Float) = 1
        _DstAlpha ("目标透明度", Float) = 10
    }
    SubShader
    {
        Tags { "RenderPipeline"="UniversalPipeline" "Queue"="Transparent" "RenderType"="Transparent" }
        ZWrite Off Cull Off
        HLSLINCLUDE
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
        TEXTURE2D(_MainTex); SAMPLER(sampler_MainTex);
        struct Input { float3 pos:POSITION; half4 tint:COLOR; float2 uv:TEXCOORD0; };
        struct Varying { float4 clip:SV_POSITION; half4 tint:COLOR; float2 uv:TEXCOORD0; float4 screen:TEXCOORD1; };
        //每个图集页沿用角色网格原有的 UV 和顶点乘色。
        Varying Project(Input v)
        {
            Varying o;
            o.clip = TransformObjectToHClip(v.pos);
            o.screen = ComputeScreenPos(o.clip);
            o.uv = v.uv; o.tint = v.tint;
            return o;
        }
        ENDHLSL
        Pass
        {
            Tags { "LightMode"="Universal2D" }
            Blend [_SrcBlend] [_DstBlend], [_SrcAlpha] [_DstAlpha]
            HLSLPROGRAM
            #pragma vertex Project
            #pragma fragment Shade
            #pragma multi_compile _ USE_SHAPE_LIGHT_TYPE_0
            #pragma multi_compile _ USE_SHAPE_LIGHT_TYPE_1
            #pragma multi_compile _ USE_SHAPE_LIGHT_TYPE_2
            #pragma multi_compile _ USE_SHAPE_LIGHT_TYPE_3
            #include "Packages/com.unity.render-pipelines.universal/Shaders/2D/Include/LightingUtility.hlsl"
            #if USE_SHAPE_LIGHT_TYPE_0
            SHAPE_LIGHT(0)
            #endif
            #if USE_SHAPE_LIGHT_TYPE_1
            SHAPE_LIGHT(1)
            #endif
            #if USE_SHAPE_LIGHT_TYPE_2
            SHAPE_LIGHT(2)
            #endif
            #if USE_SHAPE_LIGHT_TYPE_3
            SHAPE_LIGHT(3)
            #endif
            #include "Packages/com.unity.render-pipelines.universal/Shaders/2D/Include/CombinedShapeLightShared.hlsl"
            TEXTURE2D(_MaskTex); SAMPLER(sampler_MaskTex);
            half4 _DarkColor;
            //把双色结果交给 2D Renderer 的灯光，按材质混合状态输出预乘色。
            half4 Shade(Varying i) : SV_Target
            {
                half4 t = SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, i.uv);
                half3 albedo = t.rgb * i.tint.rgb + (1 - t.rgb) * _DarkColor.rgb;
                SurfaceData2D surface;
                InputData2D input;
                InitializeSurfaceData(albedo, t.a * i.tint.a, SAMPLE_TEXTURE2D(_MaskTex,sampler_MaskTex,i.uv), surface);
                InitializeInputData(i.uv, i.screen.xy / i.screen.w, input);
                half4 lit = CombinedShapeLightShared(surface, input);
                return half4(lit.rgb * lit.a, lit.a);
            }
            ENDHLSL
        }
        Pass
        {
            Tags { "LightMode"="NormalsRendering" }
            Blend SrcAlpha OneMinusSrcAlpha
            HLSLPROGRAM
            #pragma vertex Project
            #pragma fragment Normal
            #include "Packages/com.unity.render-pipelines.universal/Shaders/2D/Include/NormalsRenderingShared.hlsl"
            TEXTURE2D(_NormalMap); SAMPLER(sampler_NormalMap);
            //二维网格使用角色的 X 轴与面向相机的法线构建切线空间。
            half4 Normal(Varying i) : SV_Target
            {
                half a = SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, i.uv).a * i.tint.a;
                half3 normal = -GetViewForwardDir();
                half3 tangent = TransformObjectToWorldDir(float3(1,0,0));
                half3 bitangent = cross(normal, tangent) * GetOddNegativeScale() * -1;
                half3 detail = UnpackNormal(SAMPLE_TEXTURE2D(_NormalMap,sampler_NormalMap,i.uv));
                return NormalsRenderingShared(half4(1,1,1,a), detail, tangent, bitangent, normal);
            }
            ENDHLSL
        }
    }
}
