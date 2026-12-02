use laravel::broadcast::Channels;

/// Who may listen on which private channel. Koma broadcasts nothing yet, so no channel exists and
/// every subscription is refused; real-time features register theirs here.
pub fn routes(_channel: &mut Channels) {}
