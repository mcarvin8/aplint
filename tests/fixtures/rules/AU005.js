({
    create: function() {
        $A.newCmp(); // expect: AU005
        $A.newCmpAsync(); // expect: AU005
        $A.newCmpDeprecated(); // expect: AU005
        $A.newComponentDeprecated(); // expect: AU005
        $A.componentService.newComponent(); // expect: AU005
        $A.componentService.newComponentDeprecated(); // expect: AU005
        $A[componentService][newComponent](); // expect: AU005
        $A.createComponent();
        $A.newComponent();
        other.newCmp();
        other.componentService.newComponent();
        $A.other.newComponent();
        $A.componentService.newCmp();
        $A['componentService'].newComponent();
        $A.componentService['newComponent']();
    }
})
