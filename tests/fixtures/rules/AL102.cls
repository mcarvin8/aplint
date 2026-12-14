@IsTest
private class AL102 {
    @IsTest static void m() {
        System.assert(true); // expect: AL102
        System.assert(true, 'ok');
        System.assertEquals(1, 1); // expect: AL102
        System.assertNotEquals(1, 2, 'ok');
        Assert.areEqual(1, 1); // expect: AL102
        Assert.isTrue(true); // expect: AL102
        Assert.isNotNull(x, 'ok');
        Assert.fail(); // expect: AL102
        Assert.fail('ok');
        System.Assert.areEqual(1, 1); // expect: AL102
        System.Assert.isTrue(true, 'ok');
    }
    public class Helper {
        void h() { System.assert(true); }
    }
}
