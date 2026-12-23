// NetStream.play() of a source that does not exist.
//
// Flash Player reports the failure to the content through onStatus
// (code "NetStream.Play.StreamNotFound", level "error"). Content that waits for
// that event must be told, or it waits forever and the timeline stops advancing
// while everything else keeps running.
//
// This movie stops on frame 1 and only advances if the failure is reported.

var nc = new NetConnection();
nc.connect(null);

var ns = new NetStream(nc);
ns.onStatus = function(info) {
    trace("onStatus " + info.code + " " + info.level);
    if (info.level == "error") {
        trace("unblocked");
        play();
    }
};
ns.play("does_not_exist.flv");

trace("frame 1");
stop();
