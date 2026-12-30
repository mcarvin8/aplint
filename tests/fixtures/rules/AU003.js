({
    fire: function(component, event, helper) {
        $A.getEvt('c:Ready').fire(); // expect: AU003
        helper.send($A.getEvt('e.sample')); // expect: AU003
        $A[getEvt]('c:Ready'); // expect: AU003
        $A.getEvt('markup://c:Ready');
        $A.getEvt(eventName);
        $A.getEvt(`c:Ready`);
        $A.getEvt(42);
        $A.get('c:Ready');
        other.getEvt('c:Ready');
        $A['getEvt']('c:Ready');
        other[getEvt]('c:Ready');
        $A[other]('c:Ready');
    }
})
