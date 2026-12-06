#include "SericPartMode.h"
#include "Editor.h"
#include "EditorViewportClient.h"
#include "Engine/Selection.h"
#include "EngineUtils.h"
#include "InputCoreTypes.h"

const FName FSericPartMode::Id(TEXT("EM_SericPartPicking"));

//点击上层图像，Shift 点击时按实际绘制顺序循环该点的重叠部件。
bool FSericPartMode::HandleClick(FEditorViewportClient* Client, HHitProxy* Proxy, const FViewportClick& Click)
{
    if (Click.GetKey() != EKeys::LeftMouseButton || Click.IsAltDown() || Click.IsControlDown()) return false;
    USelection* Selection = GEditor->GetSelectedActors();
    if (!Selection || Selection->Num() != 1) return false;
    AActor* Actor = Cast<AActor>(Selection->GetSelectedObject(0));
    if (!Actor) return false;
    if (Proxy && (!Proxy->IsA(HActor::StaticGetType()) || static_cast<HActor*>(Proxy)->Actor != Actor)) return false;
    auto* Player = Actor->FindComponentByClass<USericComponent>();
    if (!Player || !Player->Character) return false;
    const TArray<FString> Hits = Player->PickSlotsFromRay(Click.GetOrigin(), Click.GetDirection());
    if (Hits.IsEmpty())
    {
        if (Player->HighlightedSlot.IsEmpty()) return false;
        Player->HighlightSlot(FString());
    }
    else
    {
        const int32 I = Click.IsShiftDown() ? (Hits.IndexOfByKey(Player->HighlightedSlot) + 1) % Hits.Num() : 0;
        Player->HighlightSlot(Hits[I]);
    }
    Focus = Player;
    Client->Invalidate();
    return true;
}

//选中另一对象后恢复上一角色的正常显示。
void FSericPartMode::ActorSelectionChangeNotify()
{
    FEdMode::ActorSelectionChangeNotify();
    if (Focus.IsValid() && !Focus->GetOwner()->IsSelected()) { Focus->HighlightSlot(FString()); Focus.Reset(); }
}

//离开点选模式时清除仅供编辑的状态。
void FSericPartMode::Exit()
{
    if (Focus.IsValid()) Focus->HighlightSlot(FString());
    Focus.Reset();
    FEdMode::Exit();
}
