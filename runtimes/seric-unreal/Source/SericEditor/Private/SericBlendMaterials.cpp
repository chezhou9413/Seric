#include "SericBlendMaterials.h"
#include "AssetRegistry/AssetRegistryModule.h"
#include "MaterialEditingLibrary.h"
#include "Materials/Material.h"
#include "Materials/MaterialExpressionCustom.h"
#include "Materials/MaterialExpressionMultiply.h"
#include "Materials/MaterialExpressionSceneColor.h"
#include "Materials/MaterialExpressionTextureSampleParameter2D.h"
#include "Materials/MaterialExpressionVectorParameter.h"
#include "Materials/MaterialExpressionVertexColor.h"
#include "Engine/Texture2D.h"

//把贴图、顶点色和双色暗部连到同一张材质图，项目已有材质优先复用。
UMaterialInterface* SericBlendMaterial(int32 Mode)
{
    static const TCHAR* Names[] = { TEXT("Normal"), TEXT("Additive"), TEXT("Multiply"), TEXT("Screen") };
    FString Name = FString(TEXT("M_Seric_")) + Names[Mode];
    FString Path = FString(TEXT("/Game/Seric/Materials/")) + Name;
    if (UMaterialInterface* Existing = LoadObject<UMaterialInterface>(nullptr, *(Path + TEXT(".") + Name), nullptr, LOAD_NoWarn))
        return Existing;
    UMaterial* Mat = NewObject<UMaterial>(CreatePackage(*Path), FName(*Name), RF_Public | RF_Standalone | RF_Transactional);
    Mat->TwoSided = true;
    Mat->SetShadingModel(MSM_Unlit);
    Mat->BlendMode = Mode == 1 ? BLEND_Additive : Mode == 2 ? BLEND_Modulate : BLEND_Translucent;
    Mat->TranslucencyPass = MTP_BeforeDOF;
    using Graph = UMaterialEditingLibrary;
    auto Tex = CastChecked<UMaterialExpressionTextureSampleParameter2D>(Graph::CreateMaterialExpression(Mat, UMaterialExpressionTextureSampleParameter2D::StaticClass(), -600, -160));
    Tex->ParameterName = TEXT("MainTex");
    Tex->Texture = LoadObject<UTexture2D>(nullptr, TEXT("/Engine/EngineResources/WhiteSquareTexture.WhiteSquareTexture"));
    auto Tint = Graph::CreateMaterialExpression(Mat, UMaterialExpressionVertexColor::StaticClass(), -600, 80);
    auto Dark = CastChecked<UMaterialExpressionVectorParameter>(Graph::CreateMaterialExpression(Mat, UMaterialExpressionVectorParameter::StaticClass(), -600, 270));
    Dark->ParameterName = TEXT("DarkColor");
    Dark->DefaultValue = FLinearColor::Black;
    auto Alpha = CastChecked<UMaterialExpressionMultiply>(Graph::CreateMaterialExpression(Mat, UMaterialExpressionMultiply::StaticClass(), -350, -260));
    Alpha->A.Connect(4, Tex);
    Alpha->B.Connect(4, Tint);
    auto Color = CastChecked<UMaterialExpressionCustom>(Graph::CreateMaterialExpression(Mat, UMaterialExpressionCustom::StaticClass(), -100, 0));
    Color->OutputType = CMOT_Float3;
    Color->Inputs.Reset();
    auto Input = [Color](const TCHAR* Label, UMaterialExpression* From)
    {
        FCustomInput Arg;
        Arg.InputName = FName(Label);
        Arg.Input.Connect(0, From);
        Color->Inputs.Add(Arg);
    };
    Input(TEXT("Page"), Tex);
    Input(TEXT("Tint"), Tint);
    Input(TEXT("Dark"), Dark);
    Input(TEXT("AlphaValue"), Alpha);
    Color->Code = TEXT("float3 rgb = Page.rgb * Tint.rgb + (1.0 - Page.rgb) * Dark.rgb; ");
    if (Mode == 2)
        Color->Code += TEXT("return lerp(1.0, rgb, AlphaValue);");
    else if (Mode == 3)
    {
        Input(TEXT("Background"), Graph::CreateMaterialExpression(Mat, UMaterialExpressionSceneColor::StaticClass(), -570, 440));
        Color->Code += TEXT("return Background.rgb + rgb * (1.0 - Background.rgb);");
    }
    else Color->Code += TEXT("return rgb;");
    Graph::ConnectMaterialProperty(Color, TEXT(""), MP_EmissiveColor);
    if (Mode != 2) Graph::ConnectMaterialProperty(Alpha, TEXT(""), MP_Opacity);
    Graph::RecompileMaterial(Mat);
    FAssetRegistryModule::AssetCreated(Mat);
    Mat->MarkPackageDirty();
    return Mat;
}
