#pragma once

#include <memory>

namespace cw2_app {
class ScheduleBackend;
}

std::unique_ptr<cw2_app::ScheduleBackend> cw2_schedule_backend_new();
