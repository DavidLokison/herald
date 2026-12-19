DELETE FROM registration_queue
  WHERE registration_id = ?
    AND status = ?;
