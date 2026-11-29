import AppKit

/// A scroll view whose two-finger swipe left or right goes back or forward, as in Finder and
/// Safari (Windows has the mouse's back and forward buttons; issue 430). It follows the
/// system's Trackpad › "Swipe between pages" (NSEvent.isSwipeTrackingFromScrollEventsEnabled)
/// and Settings › Behaviours › "Swipe to go back and forward". A list that can still scroll
/// sideways in that direction scrolls first; the swipe takes over at its edge.
@MainActor
final class SwipeScrollView: NSScrollView {
    /// Back (true) or forward (false), and whether there is somewhere to go.
    var onSwipe: ((Bool) -> Void)?
    var canSwipe: ((Bool) -> Bool)?

    /// The gesture under way has not shown its direction yet: on macOS 26 its first event
    /// (.began) often has no movement at all, which only the next ones show (issue 430).
    private var undecided = false

    override func scrollWheel(with event: NSEvent) {
        if event.phase == .began { undecided = true }
        guard undecided, event.phase == .began || event.phase == .changed else { return super.scrollWheel(with: event) }
        let dx = event.scrollingDeltaX, dy = event.scrollingDeltaY
        // nothing moved yet: wait for the next event of this gesture
        if dx == 0 && dy == 0 { return super.scrollWheel(with: event) }
        undecided = false
        guard AppSettings.swipeNavigation, NSEvent.isSwipeTrackingFromScrollEventsEnabled, abs(dx) > abs(dy), onSwipe != nil else {
            return super.scrollWheel(with: event)
        }
        // fingers moving right (a positive delta) is "back", as in Safari and Finder
        let back = dx > 0
        guard canSwipe?(back) ?? false, !canScrollSideways(towardsStart: back) else { return super.scrollWheel(with: event) }
        let canBack = canSwipe?(true) ?? false, canForward = canSwipe?(false) ?? false
        var done = false
        event.trackSwipeEvent(
            options: [.lockDirection, .clampGestureAmount], dampenAmountThresholdMin: canForward ? -1 : 0, max: canBack ? 1 : 0
        ) { [weak self] amount, phase, isComplete, _ in
            // the end can come as .ended or, on macOS 26, as .cancelled
            guard phase == .ended || phase == .cancelled, !done else { return }
            done = true
            // (a swipe that went far enough; one let go too soon springs back and goes nowhere)
            guard isComplete || abs(amount) >= 1 else { return }
            let goBack = amount != 0 ? amount > 0 : back
            MainActor.assumeIsolated { self?.onSwipe?(goBack) }
        }
    }

    /// The document can still move sideways towards its start (back) or its end (forward).
    private func canScrollSideways(towardsStart: Bool) -> Bool {
        guard let doc = documentView else { return false }
        let visible = contentView.bounds, width = doc.frame.width
        guard width > visible.width + 1 else { return false }
        return towardsStart ? visible.minX > 0.5 : visible.maxX < width - 0.5
    }
}
