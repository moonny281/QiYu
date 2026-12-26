package com.tinyime.sdk

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import kotlin.concurrent.thread

/** 充电且空闲时执行 L3 LoRA 微调。用系统 JobScheduler：零依赖、不引入任何网络权限。 */
class TinyImeFinetuneJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        thread(priority = Thread.MIN_PRIORITY) {
            if (TinyImeEngine.init(applicationContext)) TinyImeEngine.runIdleLoraFinetune()
            jobFinished(params, false)
        }
        return true
    }

    override fun onStopJob(params: JobParameters) = false

    companion object {
        private const val ID = 4001

        fun schedule(context: Context) {
            val js = context.getSystemService(JobScheduler::class.java) ?: return
            if (js.getPendingJob(ID) != null) return
            js.schedule(
                JobInfo.Builder(ID, ComponentName(context, TinyImeFinetuneJob::class.java))
                    .setRequiresCharging(true)
                    .setRequiresDeviceIdle(true)
                    .setPeriodic(24L * 60 * 60 * 1000)
                    .build()
            )
        }
    }
}
