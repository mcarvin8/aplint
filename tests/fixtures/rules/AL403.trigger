trigger AL403 on Account (before insert, before update) {
    Account a = Trigger.new[0]; // expect: AL403
    Account o = Trigger.old[0]; // expect: AL403
    Account m = Trigger.newMap.get(a.Id);
    List<Account> l = Trigger.new;
    Account h = helper.old[0];
    Account s = Trigger.sorted[0];
}
