namespace LibreHardwareMonitorWrapper.Lhm;

// Lhm takes this lock before each access to the chip of the motherboard.
// When another program holds it for too long, lhm gives up without any error.
public static class ChipLock
{
    private const string Name = @"Global\Access_ISABUS.HTP.Method";

    public static bool IsBusy()
    {
        try
        {
            if (!Mutex.TryOpenExisting(Name, out var mutex)) return false;

            using (mutex)
            {
                try
                {
                    if (!mutex.WaitOne(0)) return true;
                }
                catch (AbandonedMutexException)
                {
                    // the program which had the lock was killed: we have the lock now
                }

                mutex.ReleaseMutex();
                return false;
            }
        }
        catch (Exception e)
        {
            Logger.Info("Can't check the chip lock: " + e.Message);
            return false;
        }
    }
}
