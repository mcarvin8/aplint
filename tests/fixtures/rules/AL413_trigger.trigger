// Extra case, checked against PMD 7.30.0.
// https://github.com/SalesforceLabs/chatter-delete-blocker/blob/master/src/triggers/DisableFeedPostDeletes.trigger
/**
 * Author: Marcus Ericsson - mericsson@salesforce.com
 */
trigger DisableFeedPostDeletes on FeedItem (before delete)
{
    if (!DisableChatterDeleteDelegate.allowDelete()) {
        for(FeedItem f : Trigger.old){
            if (((String)f.parentId).startsWith('00Q') && f.type == 'TrackedChange') {
                // ok to ignore
            }
            else {
                f.addError('Your administrator has disabled feed post and comment deletions.');
            }
        }
    }

    public void setBar(Integer bar) {  // expect: AL413
         // empty
    }
}
// Extra case, checked against PMD 7.30.0.
trigger Q2 on Account (before insert) {
    if (x) { }
    for (Account a : Trigger.new) { if (y) { } }
    void z() { if (q) { } }  // expect: AL413
}
