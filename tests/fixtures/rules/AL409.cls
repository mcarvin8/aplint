public class AL409 {
    @IsTest static void annotated() { } // expect: AL409
    static testMethod void keyword() { } // expect: AL409
    static void normal() { }
}
