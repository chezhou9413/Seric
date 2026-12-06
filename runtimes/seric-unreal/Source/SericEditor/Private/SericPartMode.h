#pragma once

#include "EdMode.h"
#include "SericComponent.h"

//关卡模式在已选角色内部点选部件，导航和变换控件继续交给引擎。
class FSericPartMode : public FEdMode
{
public:
    static const FName Id;
    virtual bool HandleClick(FEditorViewportClient* Client, HHitProxy* Proxy, const FViewportClick& Click) override;
    virtual void ActorSelectionChangeNotify() override;
    virtual void Exit() override;
private:
    TWeakObjectPtr<USericComponent> Focus;
};
