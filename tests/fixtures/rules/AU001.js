$A.get('v.value');
$A.getEvt('markup://c:Ready').fire();
$A.util.addClass(component, 'ready');
$A.test.assertTrue(true);
$A.localizationService.UTCToWallTime;
$A.storageService.deleteStorage;
$A.clientService.addPostNotificationListener;
$A.componentService.addComponent;
$A.styleService.applyTokens;
$A.logger.info;
$A.devToolsService.checkAccessibility;
$A.metricsService.clearMarks;
$A.expressionService.create;
$A.util;
$A.get.apply(null, args);
$A.util.addClass.call(null, component, 'ready');
$A[util][addClass](component, 'ready');
$A.unknown(); // expect: AU001
$A.util.unknown(); // expect: AU001
$A.unknown.more.deep; // expect: AU001
$A.get.extra; // expect: AU001
$A.util.addClass.bind(component); // expect: AU001
$A['get']('v.value'); // expect: AU001
$A.util['addClass'](); // expect: AU001
$A[choose()](); // expect: AU001
$A.util.getEvt(); // expect: AU001
$A.util.util; // expect: AU001
window.$A.invalid(); // expect: AU001
this.$A.invalid(); // expect: AU001
window.$A.util.addClass(component, 'ready');
other.$A.invalid();
window.other.invalid();
this.other.invalid();
function shadowedWindow(window) { window.$A.invalid(); }
function shadowedAura($A) { window.$A.invalid(); } // expect: AU001
function local($A, window) {
    $A.invalid();
    window.$A.invalid();
    this.$A.invalid();
    return () => $A.util.invalid();
}
function run() {
    window.$A.invalid(); // expect: AU001
    const result = $A.invalid; // expect: AU001
}
