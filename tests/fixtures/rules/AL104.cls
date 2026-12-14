@IsTest(SeeAllData=true) // expect: AL104
private class AL104 {
    @IsTest(SeeAllData = false) static void ok() { }
    @IsTest(seealldata=TRUE) static void bad() { } // expect: AL104
    @IsTest static void plain() { }
}
