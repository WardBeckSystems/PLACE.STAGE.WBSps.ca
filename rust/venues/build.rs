// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The build step: it writes the endpoint catalogue of this plugin.
//!
//! Why: each module plugin has this build step. The venues plugin does not read the catalogue: plugin.rs gives
//! its endpoints itself, one for each place.

fn main() {
    wbs_plugin_build::endpoints();
}
