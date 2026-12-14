@IsTest
private class AL103 {
    static testMethod void legacy() { System.assert(true, 'x'); } // expect: AL103
    @IsTest static void modern() { System.assert(true, 'x'); }
}
