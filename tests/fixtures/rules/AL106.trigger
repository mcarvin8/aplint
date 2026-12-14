trigger AL106 on Account (before insert) { // expect: AL106
    for (Account a : Trigger.new) { a.Name = a.Name.trim(); }
}
