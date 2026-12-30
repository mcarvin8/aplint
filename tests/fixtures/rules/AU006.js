({
    fire: function(name) {
        $A.get('e.c:Ready').fire(); // expect: AU006
        $A[get]('e.force:showToast'); // expect: AU006
        $A.get('e.unqualified');
        $A.get('c:Ready');
        $A.get('v.value', 'e.c:Ready');
        $A.get(name);
        $A.get(`e.c:Ready`);
        $A.get('e.c:' + name);
        $A.getEvt('markup://c:Ready');
        other.get('e.c:Ready');
        $A['get']('e.c:Ready');
    }
})
