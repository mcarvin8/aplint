virtual class Settings {
    public Boolean unused { get; set; } // expect: AL310, AL310
    public Boolean onlyTested { get { return true; } } // expect: AL310
    public Boolean inherited { get; set; }
    public Boolean localUse { get; set; }
    public Boolean externalUse { get; set; }
    public Boolean separateLine {
        get; set;
    }
    @AuraEnabled public Boolean exposed { get; set; }
    @TestVisible private Boolean visible { get; set; }
    public void apply(Boolean unused) { localUse = unused; }
}
class SpecialSettings extends Settings {
    public void reset() { this.inherited = false; }
}
class Payload {
    public String value { get; set; }
}
class Client {
    void run(Settings settings, Payload data) {
        settings.apply(settings.externalUse);
        new SpecialSettings().reset();
    }
}
@IsTest class Tests {
    @IsTest static void check() { System.assert(new Settings().onlyTested); }
}
