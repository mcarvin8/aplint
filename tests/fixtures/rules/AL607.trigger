trigger AL607 on Account (before insert) {
    List<Contact> cs = [SELECT Id FROM Contact]; // expect: AL607
    insert cs; // expect: AL607
    for (Account a : Trigger.new) { update a; } // expect: AL607
    insert Trigger.new;
}
